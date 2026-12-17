#!/usr/bin/env python3
"""Essais du contrôle des liens `tools/check_links.py` (TEST, sans réseau).

Faux dépôt git construit dans un dossier temporaire : pages Markdown liées entre elles (lien
simple, ancre, titre en double, image, définition de référence, lien de dossier, lien dans un
bloc de code ignoré), un lien GitHub et un lien brut vers `main`, les tables de chemins du site et
de la documentation des SDK, une page du site, une pièce versée exemptée. La base passe ; chaque
cassure fait échouer le contrôle (code 1) avec un message précis : lien relatif cassé, ancre
cassée, cible hors du dépôt, chemin GitHub absent (blob et raw), ancre GitHub cassée, valeur de
`repo_paths` fausse, chemin de `docs/sdk/paths.json` absent, motif d'exclusion qui ne vise plus
rien, clé `@` inconnue dans `targets.json`, rapport du site absent, ancien chemin cité sous chacune
de ses formes (début de chemin, variable, chemin absolu, relatif, cd, jointures os.path.join,
pathlib et .join) ; aucun faux positif sur une clé de dictionnaire, `lab-tx` ou un chemin déjà
rangé ; forme courte admise dans le dossier d'arrivée seulement ; dépôt vide, exemption ou
section admise sans effet ; ancien chemin admis dans une section figée et refusé hors d'elle ;
section figée par un registre retouchée (un chemin qui prolonge l'ancien, `docs/spec/fixtures/…`,
reste admis). Le faux dépôt porte un témoin de chaque exemption et section admise. Un lien cassé d'un fichier
exempté reste non bloquant mais compté. Options : `--surcouche` (README contrôlé comme à la
racine, lien cassé repéré, fichier de surcouche devenu cible valide), `--public` (lien d'un
fichier public vers un fichier exclu, motif sans effet, rien sans l'option), entrée illisible
(code 2).

Lancement : `python tools/test_check_links.py` (étape bloquante `test_check_links` de
`tools/ci.sh`). Bibliothèque standard et git seulement.
"""

import hashlib
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ICI = Path(__file__).resolve().parent
PY = [sys.executable, "-I", "-B", "-X", "utf8"]

# Adresses composées à l'exécution : écrites en clair, elles seraient relevées par le contrôle
# lui-même dans ce fichier (liens fictifs du faux dépôt).
GITHUB = "https://github.com/" + "freeKC/VORQALUX"
RAW = "https://raw.githubusercontent.com/" + "freeKC/VORQALUX"

GUIDE = f"""# Guide

## Send a file

Text.

## Send a file

![schema](img/schema.png)

See [the notes][notes] and [the folder](../lib).

[notes]: notes.md#first-part

```text
[ignored](nowhere.md)
```

Source: {GITHUB}/blob/main/lib/src.rs and
{RAW}/main/docs/notes.md.
"""
NOTES = """# Notes

## First part

Back to [the guide](guide.md#send-a-file-1) and [itself](#first-part).
"""
SITE = {"repo_paths": {"lib": "lib", "reports": "research/reports"}}
TARGETS = {"sdk": [{"id": "rust", "paths": ["@lib"],
                    "examples": [{"source": "@lib/src.rs"}]}], "targets": []}
PATHS = {"repo": {"lib": "lib"}, "compiled_sources": ["lib/*"], "reference_texts": [],
         "excluded_from_public_export": ["STATUS.md"], "site_data": "site/data/targets.json",
         "minimal_examples": {}}
PAGE = """<p><a href="{{repo:@lib}}">code</a> <a href="{{report:R1}}">rapport</a>
<a href="{{repo:issues}}">issues</a></p>
"""
PIECE = "Archived note: [old](../../old/path.md).\n"


def temoins_des_exemptions():
    """Un fichier par exemption et par section admise de check_links.py, pour que le faux dépôt
    ne les laisse pas sans effet (ce qui est un échec) : chemin tiré du motif (« * » → « x »),
    contenu portant le début et la fin de chaque section."""
    sys.path.insert(0, str(ICI))
    try:
        import check_links as c
    finally:
        sys.path.pop(0)
    fichiers = {}
    for motif, _ in c.EXEMPTIONS + c.EXEMPTIONS_ANCIENS:
        fichiers.setdefault(motif.replace("*", "x").replace("?", "x"), "x\n")
    for motif, debut, fin, _ in c.SECTIONS_ADMISES:
        rel = motif.replace("*", "x")
        texte = fichiers.get(rel, "")
        texte += debut + "\n" + ("" if fin in (None, "titre") else fin + "\n")
        fichiers[rel] = texte
    return fichiers


def git(racine, *args):
    subprocess.run(["git", "-C", str(racine), *args], check=True, capture_output=True)


class FauxDepot:
    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="vq-check-links-")
        self.racine = Path(self.tmp.name) / "depot"
        r = self.racine
        fichiers = temoins_des_exemptions()
        fichiers |= {
            "tools/check_links.py": (ICI / "check_links.py").read_text(encoding="utf-8"),
            "docs/guide.md": GUIDE,
            "docs/notes.md": NOTES,
            "docs/img/schema.png": "png\n",
            "lib/src.rs": "fn main() {}\n",
            "research/reports/R1.md": "# R1\n",
            "research/reports/data/seance/piece.md": PIECE,
            "STATUS.md": "interne\n",
            "site/data/site.json": json.dumps(SITE),
            "site/data/targets.json": json.dumps(TARGETS),
            "docs/sdk/paths.json": json.dumps(PATHS),
            "site/content/en/page.html": PAGE,
        }
        for rel, texte in fichiers.items():
            (r / rel).parent.mkdir(parents=True, exist_ok=True)
            (r / rel).write_text(texte, encoding="utf-8")
        git(r, "init", "-q", "-b", "main")
        git(r, "add", "-A")
        self.surcouche = Path(self.tmp.name) / "surcouche"
        self.surcouche.mkdir()
        (self.surcouche / "README.md").write_text(
            "# Project\n\nRead [the guide](docs/guide.md#guide) and [security](SECURITY.md).\n",
            encoding="utf-8")
        (self.surcouche / "SECURITY.md").write_text("# Security\n", encoding="utf-8")

    def controle(self, *args):
        p = subprocess.run(PY + [str(self.racine / "tools" / "check_links.py"),
                                 "--racine", str(self.racine), *args],
                           capture_output=True, text=True, encoding="utf-8")
        return p.returncode, p.stdout + p.stderr

    def remplace(self, rel, avant, apres):
        f = self.racine / rel
        texte = f.read_text(encoding="utf-8")
        assert avant in texte, (rel, avant)
        f.write_text(texte.replace(avant, apres), encoding="utf-8")

    def nouveau(self, rel, texte):
        f = self.racine / rel
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(texte, encoding="utf-8")
        git(self.racine, "add", rel)

    def ajoute(self, rel, texte):
        f = self.racine / rel
        f.write_text(f.read_text(encoding="utf-8") + texte, encoding="utf-8")

    def fin(self):
        self.tmp.cleanup()


class ControleLiens(unittest.TestCase):
    def setUp(self):
        self.d = FauxDepot()

    def tearDown(self):
        self.d.fin()

    def echoue(self, attendu, *args):
        rc, sortie = self.d.controle(*args)
        self.assertEqual(rc, 1, sortie)
        self.assertIn(attendu, sortie)
        return sortie

    def test_base_passe(self):
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.assertIn("check_links : tout passe", sortie)
        self.assertIn("liens relatifs .md, ancres vérifiées : 3", sortie)
        self.assertIn("liens GitHub vers main : 2", sortie)

    def test_lien_casse(self):
        self.d.ajoute("docs/guide.md", "\nSee [gone](gone.md).\n")
        self.echoue("cible absente du dépôt (docs/gone.md)")

    def test_ancre_cassee(self):
        self.d.remplace("docs/notes.md", "#send-a-file-1", "#send-a-file-2")
        self.echoue("ancre « #send-a-file-2 » absente de docs/guide.md")

    def test_ancre_locale_cassee(self):
        self.d.remplace("docs/notes.md", "(#first-part)", "(#second-part)")
        self.echoue("ancre « #second-part » absente de docs/notes.md")

    def test_reference_cassee(self):
        self.d.remplace("docs/guide.md", "[notes]: notes.md", "[notes]: note.md")
        self.echoue("cible absente du dépôt (docs/note.md)")

    def test_image_cassee(self):
        self.d.remplace("docs/guide.md", "img/schema.png", "img/schema.svg")
        self.echoue("cible absente du dépôt (docs/img/schema.svg)")

    def test_hors_du_depot(self):
        self.d.ajoute("docs/guide.md", "\nSee [out](../../elsewhere.md).\n")
        self.echoue("cible hors du dépôt")

    def test_github_absent(self):
        self.d.remplace("docs/guide.md", "blob/main/lib/src.rs", "blob/main/lib/moved.rs")
        self.echoue("cible absente du dépôt (lib/moved.rs)")

    def test_github_brut_absent(self):
        self.d.remplace("docs/guide.md", "main/docs/notes.md", "main/docs/old.md")
        self.echoue("cible absente du dépôt (docs/old.md)")

    def test_github_hors_markdown(self):
        self.d.ajoute("lib/src.rs", f"// {GITHUB}/tree/main/nowhere\n")
        self.echoue("lib/src.rs:2")

    def test_github_gabarit_non_verifie(self):
        self.d.ajoute("lib/src.rs", f"// {GITHUB}/blob/main/$CHEMIN\n"
                      f"// {GITHUB}/blob/main/<chemin>\n")
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.assertIn("liens GitHub vers main : 2", sortie)

    def test_github_ancre(self):
        self.d.ajoute("lib/src.rs", f"// {GITHUB}/blob/main/docs/notes.md#third\n")
        self.echoue("ancre « #third » absente de docs/notes.md")

    def test_table_site_fausse(self):
        self.d.remplace("site/data/site.json", '"lib": "lib"', '"lib": "crates/lib"')
        self.echoue("repo_paths « lib » : cible absente du dépôt (crates/lib)")

    def test_table_sdk_fausse(self):
        self.d.remplace("docs/sdk/paths.json", '"lib": "lib"', '"lib": "libs/lib"')
        self.echoue("docs/sdk/paths.json repo « lib » : cible absente du dépôt (libs/lib)")

    def test_motif_exclusion_sans_effet(self):
        self.d.remplace("docs/sdk/paths.json", '"STATUS.md"', '"docs/reports/PI_*"')
        self.echoue("le motif « docs/reports/PI_* » ne vise aucun fichier suivi")

    def test_cle_site_inconnue(self):
        self.d.remplace("site/data/targets.json", '"@lib"', '"@web"')
        self.echoue("clé @web absente de repo_paths")

    def test_rapport_du_site_absent(self):
        self.d.remplace("site/content/en/page.html", "report:R1", "report:R2")
        self.echoue("cible absente du dépôt (research/reports/R2.md)")

    def test_exempte_compte_mais_non_bloquant(self):
        rc, sortie = self.d.controle("--detail")
        self.assertEqual(rc, 0, sortie)
        self.assertIn("1 lien(s) cassé(s) non bloquant(s)", sortie)
        self.assertIn("exempté : research/reports/data/seance/piece.md:1", sortie)

    def test_surcouche(self):
        rc, sortie = self.d.controle("--surcouche", str(self.d.surcouche))
        self.assertEqual(rc, 0, sortie)
        self.assertIn("surcouche : 2 fichier(s)", sortie)
        (self.d.surcouche / "README.md").write_text("[gone](docs/gone.md)\n", encoding="utf-8")
        self.echoue("README.md:1 : lien « docs/gone.md » : cible absente", "--surcouche",
                    str(self.d.surcouche))

    def test_surcouche_cible(self):
        self.d.ajoute("docs/guide.md", "\nSee [security](../SECURITY.md#nothing).\n")
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.assertIn("vers un fichier écrit par l'export", sortie)
        self.echoue("ancre « #nothing » absente de SECURITY.md", "--surcouche",
                    str(self.d.surcouche))

    def test_public(self):
        liste = Path(self.d.tmp.name) / "exclus.txt"
        liste.write_text("# essai\nSTATUS.md\n**/data/seance/\n", encoding="utf-8")
        rc, sortie = self.d.controle("--public", str(liste))
        self.assertEqual(rc, 0, sortie)
        self.d.ajoute("docs/guide.md", "\nSee [status](../STATUS.md).\n")
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.echoue("cible STATUS.md exclue de l'export public (motif « STATUS.md »)",
                    "--public", str(liste))

    def test_public_motif_sans_effet(self):
        liste = Path(self.d.tmp.name) / "exclus.txt"
        liste.write_text("docs/reports/PI_*\n", encoding="utf-8")
        self.echoue("le motif « docs/reports/PI_* » ne vise aucun fichier suivi",
                    "--public", str(liste))

    def test_ancien_chemin(self):
        self.d.ajoute("lib/src.rs", "// vectors: fixtures/v1.json\n")
        self.echoue("lib/src.rs:2 : ancien chemin « fixtures/v1.json » (désormais sous "
                    "docs/spec/fixtures/)")

    def test_ancien_chemin_par_variable(self):
        self.d.ajoute("lib/src.rs", '// S="$depot/tools/ff1_croise.sh"\n')
        self.echoue("ancien chemin « $depot/tools/ff1_croise.sh » (désormais sous research/tools/)")

    def test_ancien_chemin_prefixe_admis(self):
        self.d.ajoute("lib/src.rs", "// vectors: docs/spec/fixtures/v1.json, tools/sim/fixtures/x\n")
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)

    # Formes d'écriture d'un ancien chemin (relecture du 2026-12-17, C1 et B2).
    def test_anciens_chemins_toutes_formes(self):
        cas = {
            "a.sh": ("cd lab && cargo build\n", "cd lab"),
            "b.sh": ('cd "$depot"/lab\n', 'cd "$depot"/lab'),
            "c.sh": ("ls $REPO/docs/reports/x\n", "$REPO/docs/reports"),
            "d.sh": ('ls "$racine/lab/tools"\n', "$racine/lab/"),
            "e.md": ("Voir D:/x/VORQALUX_V3/docs/reports/y.\n", "VORQALUX_V3/docs/reports"),
            "f.rs": ('let p = Path::new("../../lab/crates/x");\n', "../../lab/"),
            "g.py": ('P = os.path.join(ROOT, "lab", "tools")\n', "→ lab/tools"),
            "h.py": ('P = ROOT / "docs" / "reports" / "data"\n', "→ docs/reports/data"),
            "i.py": ('M = Path("docs") / "reports" / "data"\n', "→ docs/reports/data"),
            "j.py": ('F = REPO / "fixtures" / "v1.json"\n', "→ fixtures/v1.json"),
            "k.rs": ('let p = root().join("docs").join("reports");\n', "→ docs/reports"),
            "l.py": ('B = DEPOT + "/tools/ff1h_croise_bilan.py"\n', 'DEPOT + "/tools/ff1h_croise_bilan.py'),
        }
        for rel, (texte, attendu) in cas.items():
            with self.subTest(rel=rel):
                d = FauxDepot()
                try:
                    d.nouveau(f"lib/{rel}", texte)
                    rc, sortie = d.controle()
                    self.assertEqual(rc, 1, sortie)
                    self.assertIn(f"lib/{rel}:1 : ancien chemin", sortie)
                    self.assertIn(attendu, sortie)
                finally:
                    d.fin()

    def test_pas_de_faux_positif(self):
        self.d.nouveau("lib/x.py", 'D = {"top": "lab", "n": 0}\nA = ("lab-tx", "vorqalux-tx")\n'
                       'W = "work/lab/tmp"\nP = Path("research") / "reports" / "data"\n')
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)

    def test_dossier_d_arrivee(self):
        self.d.nouveau("research/README.md", "# R\n\nThe [lab](lab/README.md) is here.\n")
        self.d.nouveau("research/lab/README.md", "# Lab\n")
        self.d.nouveau("docs/spec/README.md", "# Kit\n\n`fixtures/v1.json` holds the vectors.\n")
        self.d.nouveau("docs/spec/fixtures/v1.json", "{}\n")
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.d.nouveau("research/lab/docs/x.md", "# X\n\n`lab/tools/run.sh` runs it.\n")
        self.echoue("research/lab/docs/x.md:3 : ancien chemin « lab/ »")

    # Contrôle à vide et exemptions sans effet (C2).
    def test_depot_vide(self):
        vide = Path(self.d.tmp.name) / "vide"
        vide.mkdir()
        git(vide, "init", "-q", "-b", "main")
        p = subprocess.run(PY + [str(ICI / "check_links.py"), "--racine", str(vide)],
                           capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(p.returncode, 1, p.stdout + p.stderr)
        self.assertIn("aucun fichier suivi par git : contrôle à vide", p.stdout)

    def test_exemption_sans_effet(self):
        git(self.d.racine, "rm", "-q", "-f", "STATUS.md")
        self.echoue("exemption sans effet (aucun fichier suivi) : STATUS.md")

    def test_section_admise_sans_effet(self):
        rel = "docs/adr/0013-comparaison-des-architectures-multiresolution.md"
        (self.d.racine / rel).write_text("# ADR\n", encoding="utf-8")
        self.echoue("section admise sans effet (introuvable) : " + rel)

    # Sections admises et sections figées par un registre (B1).
    def test_section_admise(self):
        rel = "docs/adr/0013-comparaison-des-architectures-multiresolution.md"
        (self.d.racine / rel).write_text("# ADR\n\n### Rév. j (figée)\n\nVoir `docs/reports/x.md`.\n\n"
                                         "### Rév. k\n\nVoir `docs/reports/y.md`.\n", encoding="utf-8")
        sortie = self.echoue(rel + ":9 : ancien chemin « docs/reports »")
        self.assertNotIn(rel + ":5 :", sortie)

    def test_section_figee_par_un_registre(self):
        texte = "# Plan\n\n### R-9 révision\n\nTexte figé.\n\n### R-10\n\nSuite.\n"
        self.d.nouveau("research/reports/P.md", texte)
        section = "### R-9 révision\n\nTexte figé.\n"
        registre = {"textes_empreintes": {"P R-9": {
            "chemin": "docs/reports/P.md", "section": "### R-9",
            "sha256": hashlib.sha256(section.encode("utf-8")).hexdigest()}}}
        self.d.nouveau("research/reports/data/s/registre_S.json", json.dumps(registre))
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.assertIn("sections de texte figées recalculées : 1", sortie)
        self.d.remplace("research/reports/P.md", "Texte figé.", "Texte retouché.")
        self.echoue("« P R-9 » : section « ### R-9 » de research/reports/P.md retouchée")

    def test_entree_illisible(self):
        rc, sortie = self.d.controle("--surcouche", str(Path(self.d.tmp.name) / "absent"))
        self.assertEqual(rc, 2, sortie)


if __name__ == "__main__":
    unittest.main(verbosity=2)
