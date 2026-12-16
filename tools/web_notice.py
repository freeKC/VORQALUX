#!/usr/bin/env python3
"""Fichier de licence et d'avis du paquet Web `vorqalux-sender` (vorqalux-sender-notice.txt du dossier de
distribution), écrit sur la sortie standard. Appelé par tools/build-web.sh.

Composants : `cargo tree -e normal --target wasm32-unknown-unknown --prefix depth -f "{p}|{l}"`
sur crates/web-tx (le Cargo.lock du workspace y est copié par l'appelant) ; les sous-arbres des
macros procédurales (exécutées à la compilation, non liées au module) sont écartés et cités à part ;
les crates du dépôt (dépendances par chemin) sont sous la licence du projet. Pour chaque composant
du registre, les fichiers LICENSE*, LICENCE*, COPYING*, NOTICE*, COPYRIGHT*, UNLICENSE* de sa
racine dans le cache cargo (`$CARGO_HOME/registry/src/*/<nom>-<version>/`) sont reproduits, une
seule fois par texte identique. Bibliothèque standard seule ; aucune écriture, aucun accès réseau.

Ce n'est PAS l'outil de référence des notices (tools/third_party_notices.py, qui ne connaît pas
encore ce produit hors workspace) : relecture juridique NOT RUN.

Usage : python -I -X utf8 tools/web_notice.py RACINE_DU_DEPOT
"""

import hashlib
import os
import re
import subprocess
import sys
from pathlib import Path

MOTIFS = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE")


def arbre(racine: Path):
    manif = racine / "crates" / "web-tx" / "Cargo.toml"
    sortie = subprocess.run(
        ["cargo", "tree", "--manifest-path", str(manif), "-e", "normal", "--offline",
         "--target", "wasm32-unknown-unknown", "--prefix", "depth", "--no-dedupe",
         "-f", "{p}|{l}"],
        check=True, capture_output=True, text=True, encoding="utf-8").stdout
    lies, macros, projet = {}, {}, set()
    seuil = None  # profondeur d'une macro procédurale en cours d'exclusion
    for ligne in sortie.splitlines():
        m = re.match(r"^(\d+)(.*)$", ligne)
        if not m:
            continue
        prof, reste = int(m.group(1)), m.group(2)
        p, _, lic = reste.partition("|")
        p = p.strip()
        est_macro = "(proc-macro)" in p
        local = "(" in p and re.search(r"\([A-Za-z]:\\|\(/", p) is not None
        nom_version = re.sub(r"\s*\(.*$", "", p).strip()
        nom, _, version = nom_version.partition(" v")
        if seuil is not None and prof <= seuil:
            seuil = None
        cible = macros if (seuil is not None or est_macro) else lies
        if est_macro and seuil is None:
            seuil = prof
        if local:
            projet.add(f"{nom} {version}")
        else:
            cible.setdefault((nom, version), lic.strip())
    for k in list(macros):
        if k in lies:
            del macros[k]
    return lies, macros, projet


def textes(nom: str, version: str):
    base = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry" / "src"
    for index in sorted(base.glob("*")):
        d = index / f"{nom}-{version}"
        if d.is_dir():
            out = []
            for f in sorted(d.iterdir()):
                if f.is_file() and f.name.upper().startswith(MOTIFS):
                    out.append((f.name, f.read_text(encoding="utf-8", errors="replace")))
            return out
    return None


def main() -> int:
    racine = Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
    lies, macros, projet = arbre(racine)
    p = []
    w = p.append
    w("VORQALUX : vorqalux-sender (émetteur Web, EXPÉRIMENTAL / Web sender, EXPERIMENTAL)")
    w("Copyright 2026 APROGSYS")
    w("")
    w("Licence du projet / Project license : Apache-2.0 (texte en section 3 / text in section 3).")
    w("Fichiers / Files : vorqalux-sender.js, vorqalux-sender.wasm, vorqalux-sender.html.")
    w("Crates du projet compilées dans le module / Project crates in the module : "
      + ", ".join(sorted(projet)) + ".")
    w("")
    w("Le module contient aussi la bibliothèque standard de Rust (std, core, alloc et leurs")
    w("dépendances pour wasm32-unknown-unknown, dont dlmalloc), sous MIT OR Apache-2.0 /")
    w("The module also contains the Rust standard library (MIT OR Apache-2.0).")
    w("")
    w(f"1. Composants tiers liés au module / Third-party components linked into the module ({len(lies)})")
    w("")
    for (n, v), lic in sorted(lies.items()):
        w(f"  {n} {v} : {lic}")
    w("")
    w(f"2. Utilisés à la compilation seulement, non liés, cités par prudence / Build-time only ({len(macros)})")
    w("")
    for (n, v), lic in sorted(macros.items()):
        w(f"  {n} {v} : {lic}")
    w("")
    w("3. Textes de licence et mentions des composants liés / License texts and notices")
    w("   (chaque texte une seule fois, avec les composants qui le portent / each text once)")
    vus = {}
    ordre = []
    manquants = []
    apache = None
    for (n, v) in sorted(lies):
        t = textes(n, v)
        if not t:
            manquants.append(f"{n} {v}")
            continue
        for fichier, contenu in t:
            h = hashlib.sha256(contenu.replace("\r\n", "\n").strip().encode()).hexdigest()
            if h not in vus:
                vus[h] = (contenu.replace("\r\n", "\n").strip(), [])
                ordre.append(h)
            vus[h][1].append(f"{n} {v} ({fichier})")
            if apache is None and "Apache License" in contenu and "Version 2.0, January 2004" in contenu:
                apache = h
    if apache is not None:
        vus[apache][1].insert(0, "VORQALUX (licence du projet / project license)")
    for h in ordre:
        contenu, qui = vus[h]
        w("")
        w("-" * 78)
        w("Pour / For : " + "; ".join(qui))
        w("-" * 78)
        w(contenu)
    w("")
    if manquants:
        w("TEXTES ABSENTS DU CACHE CARGO (à reprendre à la source amont) : " + ", ".join(manquants))
    w("Engendré par tools/web_notice.py ; relecture juridique NOT RUN.")
    sys.stdout.buffer.write(("\n".join(p) + "\n").encode("utf-8"))
    return 1 if manquants else 0


if __name__ == "__main__":
    sys.exit(main())
