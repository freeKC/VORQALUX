#!/usr/bin/env python3
"""Extrait du TEXTE de la RFC 6330 les tables dont l'oracle a besoin, vers tables.json.

Entrée : le fichier texte de l'éditeur des RFC (rfc6330.txt), dont le SHA-256 est contrôlé. Rien
ne vient de la crate `raptorq` ni du code Rust : c'est ce qui rend l'oracle indépendant.

Usage (le texte n'est pas dans le dépôt ; tables.json y est, l'oracle n'a pas besoin du texte) :
    python -I -X utf8 crates/rx/tests/petits_contenus/extraire_tables.py rfc6330.txt [--check]

Avec --check, compare à tables.json sans rien écrire. Bibliothèque standard seulement.
"""

import hashlib
import json
import re
import sys
from pathlib import Path

SHA256_RFC = "87f6da89cc325987cb2910d1c124f74eaeac5c86a83f962cf347c0cc66321ace"
SORTIE = Path(__file__).with_name("tables.json")


def section(texte, debut, fin):
    """Texte entre deux titres de section (dernière occurrence : la première est le sommaire)."""
    i = [m.start() for m in re.finditer(rf"^{re.escape(debut)}", texte, re.M)][-1]
    j = texte.index(f"\n{fin}", i)
    corps = texte[i:j].split("\n", 1)[1]
    # Pieds et têtes de page.
    return "\n".join(
        l for l in corps.split("\n")
        if not re.match(r"^(Luby, et al\.|RFC 6330 )", l)
    )


def octets_ou_mots(corps, combien):
    """Nombres d'une table, après sa phrase d'introduction (« … : »)."""
    lignes = [l for l in corps.split("\n") if re.fullmatch(r"\s*\d[\d,\s]*\.?\s*", l)]
    nombres = [int(n) for n in re.findall(r"\d+", "\n".join(lignes))]
    if len(nombres) != combien:
        raise SystemExit(f"{len(nombres)} nombres lus, {combien} attendus")
    return nombres


def main():
    args = [a for a in sys.argv[1:] if a != "--check"]
    if len(args) != 1:
        raise SystemExit(__doc__)
    brut = Path(args[0]).read_bytes()
    sha = hashlib.sha256(brut).hexdigest()
    if sha != SHA256_RFC:
        raise SystemExit(f"texte inattendu : SHA-256 {sha}")
    t = brut.decode("ascii").replace("\r\n", "\n").replace("\f", "\n")
    v = [
        octets_ou_mots(section(t, a, b), 256)
        for a, b in [("5.5.1.", "5.5.2."), ("5.5.2.", "5.5.3."),
                     ("5.5.3.", "5.5.4."), ("5.5.4.", "5.6.")]
    ]
    degres = {}
    for ligne in section(t, "5.3.5.2.", "5.3.5.3.").split("\n"):
        champs = [c.strip() for c in ligne.strip().strip("|").split("|")]
        if len(champs) == 4 and champs[0].isdigit():
            for d, f in (champs[:2], champs[2:]):
                if d:
                    degres[int(d)] = int(f)
    if sorted(degres) != list(range(31)):
        raise SystemExit("table 1 incomplète")
    k_prime = [
        [int(c) for c in m.groups()]
        for m in re.finditer(r"^\s*\| (\d+)\s*\| (\d+)\s*\| (\d+)\s*\| (\d+)\s*\| (\d+)\s*\|$",
                             section(t, "5.6. ", "5.7. "), re.M)
    ]
    if len(k_prime) != 477 or k_prime != sorted(k_prime) or k_prime[-1][0] != 56403:
        raise SystemExit(f"table 2 : {len(k_prime)} lignes")
    tables = {
        "source": "RFC 6330 (IETF Trust, 2011), texte de l'éditeur des RFC ; voir LICENCE_TABLES.txt",
        "sha256_du_texte": SHA256_RFC,
        "V0": v[0], "V1": v[1], "V2": v[2], "V3": v[3],
        "table1_f": [degres[d] for d in range(31)],
        "table2_colonnes": ["K'", "J", "S", "H", "W"],
        # Seules lignes utiles aux records VORQALUX (K de 1 024 à 1 028) et leurs voisines, qui
        # établissent que 1 032 est le plus petit K' qui convienne.
        "table2": [l for l in k_prime if 900 <= l[0] <= 1100],
        "OCT_EXP": octets_ou_mots(section(t, "5.7.3.", "5.7.4."), 510),
    }
    texte = json.dumps(tables, ensure_ascii=False, indent=0).replace(",\n", ", ")
    if "--check" in sys.argv:
        if json.loads(SORTIE.read_text(encoding="utf-8")) != tables:
            raise SystemExit("tables.json différent du texte de la RFC")
        print("tables.json conforme au texte de la RFC 6330")
    else:
        SORTIE.write_text(texte + "\n", encoding="utf-8", newline="\n")
        print(f"{SORTIE.name} écrit")


main()
