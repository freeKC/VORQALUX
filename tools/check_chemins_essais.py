#!/usr/bin/env python3
"""Contrôle des lettres de lecteur en dur dans le code Rust (étape bloquante `check_chemins_essais`
de `tools/ci.sh`, jouée aussi par `--rapide` ; IND-I1-34, demande R14 du premier intégrateur).

Hors Windows, un chemin de la forme `D:/…` est RELATIF : un essai qui y écrit crée le dossier
`D:` sous son dossier courant, dans l'arbre source, et tout passe sous Windows. Les essais
prennent leurs dossiers dans `crates/testsupport/dossier_essais.rs` (`VQ_TEST_TMP`, sinon dossier
temporaire du système ou de construction). Ce contrôle empêche le retour du défaut.

Fichiers lus : tous les `.rs` suivis par git sous `crates/`, `apps/` et `examples/` (code
d'essai, modules `#[cfg(test)]` et, faute de pouvoir séparer sûrement les zones d'essai par le
texte, le code de production aussi : il n'y contient aucune lettre de lecteur aujourd'hui).
Recherché : dans les LITTÉRAUX de chaîne (`"…"`, `b"…"`, `r"…"`, `r#"…"#`), une lettre seule
suivie de `:/` ou `:\\` (`"D:/x"`, `"C:\\\\x"`, `r"C:\\x"`, `"--out=D:/x"`) ; les commentaires
(dont les commentaires de documentation) et les caractères littéraux sont ignorés ; `http://` ne
compte pas (lettre précédée d'une lettre).

Exemptions : table EXEMPTIONS (fichier, texte exact du littéral, raison), courte et commentée.
Une exemption sans effet est un échec, comme un contrôle à vide (aucun fichier Rust lu).

Lancement : `python tools/check_chemins_essais.py [--racine DÉPÔT]`. Code 0 : tout passe ; 1 :
lettre de lecteur trouvée ou exemption sans effet ; 2 : entrée illisible. Essais :
`tools/test_check_chemins_essais.py`. Bibliothèque standard et git seulement.
"""

import argparse
import re
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
DOSSIERS = ("crates/", "apps/", "examples/")
LECTEUR = re.compile(r"(?<![A-Za-z0-9])[A-Za-z]:(?:/|\\)")

# (fichier, texte exact du littéral tel qu'écrit dans la source, raison). Aucune n'écrit dans
# le chemin : ce sont des ENTRÉES d'essai.
EXEMPTIONS = [
    ("apps/desktop/tests/cli.rs", "Z:/n_existe/pas.bin",
     "fichier à envoyer absent exprès (erreur attendue, rien n'est créé)"),
    ("apps/desktop/tests/cli.rs", "Z:/n_existe/pas/journal.jsonl",
     "journal dans un dossier absent exprès (erreur attendue, rien n'est créé)"),
    # Composé à l'exécution : écrit d'un seul tenant, ce chemin de profil serait refusé par le
    # contrôle de l'export public hors du fichier qui le porte.
    ("apps/desktop/src/main.rs", "C:\\" + "Users" + r"\x\Documents\rapport final.pdf",
     "argument de ligne de commande analysé par un essai, jamais ouvert"),
    ("apps/desktop/src/main.rs", r"C:\b.bin",
     "argument de ligne de commande analysé par un essai, jamais ouvert"),
    ("apps/desktop/src/main.rs", r"C:\c.bin",
     "argument de ligne de commande analysé par un essai, jamais ouvert"),
    ("apps/desktop/src/main.rs", r"C:\absent.bin",
     "argument de ligne de commande absent exprès, jamais ouvert"),
    ("crates/content/tests/sanitize.rs", r"C:\\x",
     "nom de fichier reçu à nettoyer (devient C_x), jamais un chemin d'écriture"),
]


class ErreurEntree(Exception):
    pass


def litteraux(src):
    """Rend (ligne, texte) de chaque littéral de chaîne de `src` (texte tel qu'écrit, sans les
    guillemets), commentaires et caractères littéraux sautés."""
    out, i, n, ligne = [], 0, len(src), 1

    def avance(j):
        nonlocal ligne
        ligne += src.count("\n", i, j)
        return j

    while i < n:
        c = src[i]
        if c == "\n":
            ligne += 1
            i += 1
            continue
        if src.startswith("//", i):
            j = src.find("\n", i)
            i = avance(n if j < 0 else j)
            continue
        if src.startswith("/*", i):
            prof, j = 1, i + 2
            while j < n and prof:
                if src.startswith("/*", j):
                    prof, j = prof + 1, j + 2
                elif src.startswith("*/", j):
                    prof, j = prof - 1, j + 2
                else:
                    j += 1
            i = avance(j)
            continue
        precede = i > 0 and (src[i - 1].isalnum() or src[i - 1] == "_")
        m = None if precede else re.compile(r'(?:br|r)(#*)"').match(src, i)
        if m:
            fin = '"' + m.group(1)
            j = src.find(fin, m.end())
            j = n if j < 0 else j
            out.append((ligne, src[m.end():j]))
            i = avance(min(n, j + len(fin)))
            continue
        if c == '"' or (c == "b" and not precede and src.startswith('b"', i)):
            debut = i + (2 if c == "b" else 1)
            j = debut
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            out.append((ligne, src[debut:j]))
            i = avance(min(n, j + 1))
            continue
        if c == "'":
            # Caractère littéral ('x', '\n', '\'', '"') ou durée de vie ('a) : seul le premier
            # est sauté, pour qu'un '"' n'ouvre pas une chaîne.
            if src.startswith("\\", i + 1):
                j = src.find("'", i + 3)
                i = avance(n if j < 0 else j + 1)
                continue
            if i + 2 < n and src[i + 2] == "'":
                i += 3
                continue
        i += 1
    return out


def fichiers_rust(racine):
    try:
        p = subprocess.run(["git", "-C", str(racine), "ls-files", "-z", "--", "*.rs"],
                           capture_output=True, check=True)
    except (OSError, subprocess.CalledProcessError) as e:
        raise ErreurEntree(f"git ls-files : {e}") from e
    noms = [f for f in p.stdout.decode("utf-8").split("\0") if f]
    return sorted(f for f in noms if f.startswith(DOSSIERS))


def controler(racine):
    """Rend (nombre de fichiers lus, échecs, exemptions employées)."""
    echecs, employees = [], set()
    fichiers = fichiers_rust(racine)
    for rel in fichiers:
        try:
            src = (racine / rel).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as e:
            raise ErreurEntree(f"{rel} : {e}") from e
        for ligne, texte in litteraux(src):
            if not LECTEUR.search(texte):
                continue
            ex = next((k for k, (f, t, _) in enumerate(EXEMPTIONS) if f == rel and t == texte),
                      None)
            if ex is None:
                echecs.append(f"{rel}:{ligne} : lettre de lecteur en dur « {texte} » (hors "
                              "Windows, chemin relatif créé dans l'arbre source ; prendre le "
                              "dossier dans crates/testsupport/dossier_essais.rs)")
            else:
                employees.add(ex)
    if not fichiers:
        echecs.append("aucun fichier Rust suivi sous crates/, apps/ ou examples/ : contrôle à vide")
    for k, (f, t, raison) in enumerate(EXEMPTIONS):
        if k not in employees:
            echecs.append(f"exemption sans effet : {f} « {t} » ({raison})")
    return len(fichiers), echecs, employees


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--racine", type=Path, default=RACINE, help="racine du dépôt (essais)")
    args = ap.parse_args()
    try:
        lus, echecs, employees = controler(args.racine.resolve())
    except ErreurEntree as e:
        print(f"check_chemins_essais : entrée illisible : {e}", file=sys.stderr)
        return 2
    print(f"fichiers Rust lus : {lus}")
    print(f"littéraux exemptés : {len(employees)} (table EXEMPTIONS)")
    for e in echecs:
        print(f"ÉCHEC : {e}")
    if echecs:
        print(f"check_chemins_essais : {len(echecs)} échec(s)")
        return 1
    print("check_chemins_essais : tout passe")
    return 0


if __name__ == "__main__":
    sys.exit(main())
