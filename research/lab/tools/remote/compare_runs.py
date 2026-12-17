#!/usr/bin/env python3
"""Compare champ par champ deux sorties de `vqlab` (analyse, codes) produites sur deux machines à
partir du MÊME jeu de captures : contrôle d'équivalence Windows / machine de calcul (mode B,
PROCEDURE.md §0 ; `vqremote.sh equiv`).

Usage : python -I -B -X utf8 research/lab/tools/remote/compare_runs.py <dossier A> <dossier B>
            [--rel-tol R] [--abs-tol A] [--strict] [--json SORTIE]

Compare tous les fichiers .json et .csv présents sous les deux dossiers (récursivement) :
  - JSON : mêmes clés, mêmes longueurs de listes, valeur par valeur ;
  - CSV : même en-tête, même nombre de lignes, cellule par cellule.
Sont EXCLUS (seulement) : les champs de durée d'exécution (`wall_s`, `decode_mbit_s`,
`decode_mbit_s_per_thread` : coût de décodage chronométré) et les chaînes qui sont des chemins de
fichiers des deux côtés. Les entiers (compteurs de blocs, d'images, horodatages) et les chaînes
doivent être IDENTIQUES ; les flottants sont égaux à la tolérance près (|a − b| ≤ abs + rel ×
max(|a|, |b|)). Tolérance du contrôle d'équivalence Windows / machine de calcul (fixée le
2026-12-03 sur l'étape A-m6 simulée, PROCEDURE.md §8.3) : rel 1e-9, abs 0, sauf les champs
`s_opt*` (argmax d'une courbe de GMI plate : l'abscisse bouge de 2e-6 en relatif quand la GMI
elle-même ne bouge que de 2e-11) : rel 1e-5. `--rel-tol 0 --strict` exige l'égalité exacte.
Les écarts sont chiffrés (nombre, écart absolu et relatif maximal, exemples) ; un entier
différent dans codes_states.csv ou codes.csv change des blocs décodés, il est signalé comme tel.
Code de sortie : 0 équivalents (à la tolérance), 1 écart hors tolérance, 2 usage.
"""
import csv
import json
import math
import os
import re
import sys

IGNORE_KEYS = frozenset({"wall_s", "decode_mbit_s", "decode_mbit_s_per_thread"})
PATH_RE = re.compile(r"^(?:[A-Za-z]:[\\/]|/|\\\\)")
INT_RE = re.compile(r"^[+-]?\d+$")
FLOAT_RE = re.compile(r"^[+-]?(?:\d+\.?\d*(?:[eE][+-]?\d+)?|\.\d+(?:[eE][+-]?\d+)?|inf|NaN|nan)$")
# Fichiers dont un entier différent signifie un bloc décodé (ou correct) différent.
BLOCK_FILES = ("codes_states.csv", "codes.csv", "best.csv", "best.json", "codes.json")
# Tolérance du contrôle d'équivalence (voir la docstring) ; champs à tolérance propre.
EQUIV_REL_TOL = 1e-9
ARGMAX_REL_TOL = {"s_opt": 1e-5, "s_opt_gauss": 1e-5, "s_opt_hist": 1e-5}


class FileDiff:
    def __init__(self, rel, rel_tol, abs_tol, key_tol=None):
        self.rel, self.rel_tol, self.abs_tol = rel, rel_tol, abs_tol
        self.key_tol = key_tol or {}
        self.values = 0          # valeurs comparées
        self.ignored = 0         # valeurs exclues (durées, chemins)
        self.diff = 0            # valeurs différentes (même dans la tolérance)
        self.out = 0             # valeurs hors tolérance (ou structure différente)
        self.int_diff = 0        # entiers différents
        self.max_abs = 0.0
        self.max_rel = 0.0
        self.examples = []

    def _example(self, where, a, b, note):
        if len(self.examples) < 12:
            self.examples.append({"ou": where, "a": a, "b": b, "note": note})

    def structure(self, where, note):
        self.out += 1
        self._example(where, None, None, note)

    def value(self, where, a, b, key=None):
        """a, b : valeurs JSON déjà décodées (int, float, str, bool, None) ; key : nom du champ
        ou de la colonne (tolérance propre éventuelle)."""
        self.values += 1
        if isinstance(a, bool) or isinstance(b, bool) or a is None or b is None:
            if a != b or type(a) is not type(b):
                self.diff += 1
                self.out += 1
                self._example(where, a, b, "différent")
            return
        if isinstance(a, int) and isinstance(b, int):
            if a != b:
                self.diff += 1
                self.out += 1
                self.int_diff += 1
                self._example(where, a, b, "entier différent")
            return
        if isinstance(a, (int, float)) and isinstance(b, (int, float)):
            self.number(where, float(a), float(b), self.key_tol.get(key, self.rel_tol))
            return
        if isinstance(a, str) and isinstance(b, str) and PATH_RE.match(a) and PATH_RE.match(b):
            self.values -= 1
            self.ignored += 1
            return
        if a != b:
            self.diff += 1
            self.out += 1
            self._example(where, a, b, "différent")

    def number(self, where, a, b, rel_tol):
        if a == b or (math.isnan(a) and math.isnan(b)):
            return
        self.diff += 1
        d = abs(a - b)
        m = max(abs(a), abs(b))
        r = d / m if m > 0 else math.inf
        if math.isfinite(d):
            self.max_abs = max(self.max_abs, d)
            self.max_rel = max(self.max_rel, r)
        ok = math.isfinite(d) and d <= self.abs_tol + rel_tol * m
        if not ok:
            self.out += 1
        self._example(where, a, b, f"écart {d:.3g} (relatif {r:.3g}){'' if ok else ' HORS tolérance'}")

    def summary(self):
        return {"fichier": self.rel, "valeurs": self.values, "exclues": self.ignored,
                "differentes": self.diff, "hors_tolerance": self.out, "entiers_differents": self.int_diff,
                "ecart_abs_max": self.max_abs, "ecart_rel_max": self.max_rel,
                "blocs_touches": self.int_diff > 0 and os.path.basename(self.rel) in BLOCK_FILES,
                "exemples": self.examples}


def cell(s):
    """Valeur d'une cellule CSV : int, float ou chaîne."""
    t = s.strip()
    if INT_RE.match(t):
        return int(t)
    if FLOAT_RE.match(t):
        return float(t)
    return s


def walk_json(fd, where, a, b, key=None):
    if isinstance(a, dict) and isinstance(b, dict):
        if set(a) != set(b):
            fd.structure(where, f"clés différentes : {sorted(set(a) ^ set(b))[:6]}")
        for k in sorted(set(a) & set(b)):
            if k in IGNORE_KEYS:
                fd.ignored += 1
                continue
            walk_json(fd, f"{where}.{k}", a[k], b[k], k)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            fd.structure(where, f"longueurs {len(a)} ≠ {len(b)}")
        for i, (x, y) in enumerate(zip(a, b)):
            walk_json(fd, f"{where}[{i}]", x, y, key)
    elif isinstance(a, (dict, list)) or isinstance(b, (dict, list)):
        fd.structure(where, "types différents")
    else:
        fd.value(where, a, b, key)


def compare_json(fd, pa, pb):
    with open(pa, encoding="utf-8") as fa, open(pb, encoding="utf-8") as fb:
        walk_json(fd, "", json.load(fa), json.load(fb))


def compare_csv(fd, pa, pb):
    with open(pa, encoding="utf-8", newline="") as fa, open(pb, encoding="utf-8", newline="") as fb:
        ra, rb = list(csv.reader(fa)), list(csv.reader(fb))
    if not ra or not rb:
        if ra != rb:
            fd.structure("", "fichier vide d'un seul côté")
        return
    if ra[0] != rb[0]:
        fd.structure("en-tête", "en-têtes différents")
        return
    head = ra[0]
    if len(ra) != len(rb):
        fd.structure("", f"{len(ra) - 1} ≠ {len(rb) - 1} lignes")
    for i, (x, y) in enumerate(zip(ra[1:], rb[1:]), start=2):
        if len(x) != len(y):
            fd.structure(f"ligne {i}", "nombre de colonnes différent")
            continue
        for col, u, v in zip(head, x, y):
            if col in IGNORE_KEYS:
                fd.ignored += 1
                continue
            fd.value(f"ligne {i} {col}", cell(u), cell(v), col)


def files_under(root):
    out = set()
    for d, _, names in os.walk(root):
        for n in names:
            if n.endswith((".json", ".csv")):
                out.add(os.path.relpath(os.path.join(d, n), root).replace(os.sep, "/"))
    return out


def compare_trees(a, b, rel_tol=EQUIV_REL_TOL, abs_tol=0.0, skip=("remote.json",), key_tol=None):
    """Compare les .json / .csv de deux dossiers ; `skip` : noms de fichiers à ne pas comparer
    (remote.json, propre à la machine de calcul) ; `key_tol` : {champ: tolérance relative}
    (défaut ARGMAX_REL_TOL si rel_tol > 0, aucune en mode strict). Rend un dict de synthèse."""
    if key_tol is None:
        key_tol = dict(ARGMAX_REL_TOL) if rel_tol > 0 else {}
    fa = {f for f in files_under(a) if os.path.basename(f) not in skip}
    fb = {f for f in files_under(b) if os.path.basename(f) not in skip}
    files = []
    for rel in sorted(fa | fb):
        fd = FileDiff(rel, rel_tol, abs_tol, key_tol)
        if rel not in fa or rel not in fb:
            fd.structure("", "absent de " + ("A" if rel not in fa else "B"))
        elif rel.endswith(".json"):
            compare_json(fd, os.path.join(a, rel), os.path.join(b, rel))
        else:
            compare_csv(fd, os.path.join(a, rel), os.path.join(b, rel))
        files.append(fd.summary())
    tot = {k: sum(f[k] for f in files) for k in ("valeurs", "exclues", "differentes", "hors_tolerance",
                                                    "entiers_differents")}
    return {"a": a, "b": b, "rel_tol": rel_tol, "abs_tol": abs_tol, "tolerances_par_champ": key_tol,
            "fichiers": files, **tot,
            "ecart_abs_max": max((f["ecart_abs_max"] for f in files), default=0.0),
            "ecart_rel_max": max((f["ecart_rel_max"] for f in files), default=0.0),
            "blocs_touches": any(f["blocs_touches"] for f in files),
            "identiques": all(f["differentes"] == 0 and f["hors_tolerance"] == 0 for f in files),
            "equivalents": all(f["hors_tolerance"] == 0 for f in files)}


def render(rep, title=""):
    lines = [title] if title else []
    for f in rep["fichiers"]:
        state = ("identique" if f["differentes"] == 0 and f["hors_tolerance"] == 0 else
                 "dans la tolérance" if f["hors_tolerance"] == 0 else "ÉCART")
        lines.append(f"  {f['fichier']} : {state} ({f['valeurs']} valeurs, {f['exclues']} exclues, "
                     f"{f['differentes']} différentes, écart relatif max {f['ecart_rel_max']:.3g})")
        for e in f["exemples"][:3] if f["differentes"] or f["hors_tolerance"] else []:
            lines.append(f"      {e['ou']} : {e['a']!r} / {e['b']!r} - {e['note']}")
    verdict = ("IDENTIQUES" if rep["identiques"] else "ÉQUIVALENTS à la tolérance" if rep["equivalents"]
               else "DIFFÉRENTS")
    kt = rep.get("tolerances_par_champ") or {}
    ktxt = (", " + ", ".join(f"{k} {v:g}" for k, v in sorted(kt.items()))) if kt else ""
    lines.append(f"  bilan : {verdict} - {rep['valeurs']} valeurs comparées, {rep['exclues']} exclues "
                 f"(durées, chemins), {rep['differentes']} différentes, {rep['hors_tolerance']} hors "
                 f"tolérance (rel {rep['rel_tol']:g}{ktxt}, abs {rep['abs_tol']:g}), écart relatif max "
                 f"{rep['ecart_rel_max']:.3g}, blocs décodés touchés : {'OUI' if rep['blocs_touches'] else 'non'}")
    return "\n".join(lines)


def main(argv):
    args, opts = [], {"--rel-tol": EQUIV_REL_TOL, "--abs-tol": 0.0, "--json": None}
    strict = False
    it = iter(argv)
    for a in it:
        if a == "--strict":
            strict = True
        elif a in opts:
            v = next(it, None)
            if v is None:
                print(__doc__)
                return 2
            opts[a] = v if a == "--json" else float(v)
        else:
            args.append(a)
    if len(args) != 2 or not all(os.path.isdir(x) for x in args):
        print(__doc__)
        return 2
    rep = compare_trees(args[0], args[1], 0.0 if strict else opts["--rel-tol"], opts["--abs-tol"],
                        key_tol={} if strict else None)
    print(render(rep, f"comparaison {args[0]} / {args[1]}"))
    if opts["--json"]:
        with open(opts["--json"], "w", encoding="utf-8", newline="\n") as fh:
            json.dump(rep, fh, ensure_ascii=False, indent=1)
            fh.write("\n")
    return 0 if rep["equivalents"] else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
