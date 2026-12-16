#!/usr/bin/env python3
"""Essais des contrôles de la documentation des SDK et de la règle DEP-4 (TEST, sans réseau).

1. `tools/check_sdk_docs.py` sur un faux dépôt git construit dans un dossier temporaire : la page
   de base passe ; chaque contournement relevé par la relecture du 2026-12-16 (bloc sans langage,
   bloc `~~~`, langage abrégé, bloc indenté, `pending` inventé, source non admise, gras en `__`,
   ancre absente, tour « not just ») et chaque règle de publication (promesse juridique,
   identifiant interne, fichier non publié, lien hors git ou exclu) fait échouer le contrôle ;
   `--ref` inconnue rend 2 ; le mode strict refuse un extrait NOT RUN et l'absence du site ;
   la table `docs/sdk/paths.json` : chemin de la table absent de git, clé de status.json absente
   de la table, chemin cité en code qui n'existe pas.
2. `tools/check_deps.py` sur une copie des seuls `Cargo.toml` et `Cargo.lock` du dépôt : DEP-4
   strict passe telle quelle et échoue quand l'exemple `examples/rust` dépend de `vq-rx`.

Lancement : `python tools/test_controles_sdk.py` (étape bloquante `test_controles_sdk` de
`tools/ci.sh`). Bibliothèque standard et git seulement.
"""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ICI = Path(__file__).resolve().parent
DEPOT = ICI.parent
PY = [sys.executable, "-I", "-B", "-X", "utf8"]

STATUS = """{
  "schema": "vorqalux.sdk.status/1",
  "updated": "2026-12-16",
  "stacks": [
    {"id": "rust", "name": {"en": "Rust", "fr": "Rust"}, "doc": "rust.md",
     "emission": {"status": "experimental", "summary": {"en": "Works.", "fr": "Marche."}},
     "reception": {"status": "experimental", "summary": {"en": "Works.", "fr": "Marche."}},
     "paths": ["demo"]}
  ]
}
"""
TABLE = """{
  "repo": {"demo": "examples/demo"},
  "compiled_sources": ["examples/*"],
  "reference_texts": [],
  "excluded_from_public_export": ["STATUS.md", "docs/product/*"],
  "site_data": "site/data/targets.json",
  "minimal_examples": {}
}
"""
EXEMPLE = """fn main() {}
// ANCHOR: demo
pub fn demo() -> u32 {
    7
}
// ANCHOR_END: demo
"""
INDEX = """# Start here

See [rust.md](rust.md#send-a-file).

<!-- status-table:begin -->
<!-- status-table:end -->
"""
RUST = """# Rust

## Send a file

The example below is compiled and run by the tests.

<!-- snippet: examples/demo/ex.rs#demo -->
```rust
```

```sh
cargo run
```
"""


def git(racine, *args):
    subprocess.run(["git", "-C", str(racine), *args], check=True, capture_output=True)


class FauxDepot:
    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="vq-check-sdk-")
        self.racine = Path(self.tmp.name)
        r = self.racine
        (r / "tools").mkdir()
        shutil.copy(ICI / "check_sdk_docs.py", r / "tools" / "check_sdk_docs.py")
        (r / "examples" / "demo").mkdir(parents=True)
        (r / "examples" / "demo" / "ex.rs").write_text(EXEMPLE, encoding="utf-8")
        for langue in ("en", "fr"):
            d = r / "docs" / "sdk" / langue
            d.mkdir(parents=True)
            (d / "index.md").write_text(INDEX, encoding="utf-8")
            (d / "rust.md").write_text(RUST, encoding="utf-8")
        (r / "docs" / "sdk" / "status.json").write_text(STATUS, encoding="utf-8")
        (r / "docs" / "sdk" / "paths.json").write_text(TABLE, encoding="utf-8")
        (r / "docs" / "sdk" / "README.md").write_text("notes\n", encoding="utf-8")
        (r / "STATUS.md").write_text("interne\n", encoding="utf-8")
        (r / "docs" / "product").mkdir()
        (r / "docs" / "product" / "PLAN_INTERNE.md").write_text("interne\n", encoding="utf-8")
        git(r, "init", "-q", "-b", "main")
        git(r, "config", "user.email", "essai@example.invalid")
        git(r, "config", "user.name", "essai")
        git(r, "add", "-A")
        git(r, "commit", "-q", "-m", "base")
        rc, sortie = self.controle("--update")
        assert rc == 0, sortie
        git(r, "commit", "-q", "-am", "extraits et tableaux")

    def controle(self, *args):
        p = subprocess.run(PY + [str(self.racine / "tools" / "check_sdk_docs.py"),
                                 "--racine", str(self.racine), *args],
                           capture_output=True, text=True, encoding="utf-8")
        return p.returncode, p.stdout + p.stderr

    def ajoute(self, texte, langue="en"):
        page = self.racine / "docs" / "sdk" / langue / "rust.md"
        page.write_text(page.read_text(encoding="utf-8") + "\n" + texte + "\n", encoding="utf-8")

    def fin(self):
        self.tmp.cleanup()


class ControleDocs(unittest.TestCase):
    def setUp(self):
        self.d = FauxDepot()

    def tearDown(self):
        self.d.fin()

    def echoue(self, texte, attendu, langue="en"):
        self.d.ajoute(texte, langue)
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 1, sortie)
        self.assertIn(attendu, sortie)

    def test_base_passe(self):
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.assertIn("tout passe (0 extrait(s) NOT RUN, site NOT RUN)", sortie)

    def test_1_bloc_sans_langage(self):
        self.echoue("```\nfn invented() {}\n```", "sans langage")

    def test_2_bloc_tilde(self):
        self.echoue("~~~rust\nfn invented() {}\n~~~", "« rust » sans marqueur")

    def test_2_bloc_a_attributs(self):
        self.echoue("```rust,ignore\nfn invented() {}\n```", "« rust » sans marqueur")

    def test_3_langage_abrege(self):
        self.echoue("```kt\nfun invented() {}\n```", "« kt » sans marqueur")

    def test_4_bloc_indente(self):
        self.echoue("Text.\n\n    fn invented() {}\n", "bloc de code indenté")

    def test_5_pending_invente(self):
        self.echoue("<!-- snippet: docs/does/not/exist.rs#x pending=\"lot/nimporte\" -->\n"
                    "```rust\n```", "source non admise")

    def test_5_pending_branche_inconnue(self):
        self.echoue("<!-- snippet: examples/demo/absent.rs#x pending=\"lot/nimporte\" -->\n"
                    "```rust\n```", "introuvable")

    def test_5_pending_branche_deja_fusionnee(self):
        git(self.d.racine, "branch", "lot/fusionnee")
        self.echoue("<!-- snippet: examples/demo/absent.rs#x pending=\"lot/fusionnee\" -->\n"
                    "```rust\n```", "déjà fusionnée")

    def test_6_source_non_admise(self):
        self.echoue("<!-- snippet: docs/sdk/README.md -->\n```text\nnotes\n```",
                    "source non admise")

    def test_7_gras_souligne(self):
        self.echoue(" ".join(["__mot__"] * 5), "passages en gras")

    def test_8_ancre_absente(self):
        self.echoue("See [index](index.md#no-such-anchor).", "ancre absente")

    def test_9_tournure_pas_seulement(self):
        self.echoue("It is not just a library, it is a platform.", "tournure interdite")

    def test_promesse_juridique(self):
        self.echoue("There is no fee and nobody needs anyone's permission.", "tournure interdite")

    def test_promesse_juridique_fr(self):
        self.echoue("Personne n'a besoin de notre accord, et il n'y a aucune redevance.",
                    "tournure interdite", "fr")

    def test_identifiant_interne(self):
        self.echoue("See backlog line IND-I1-13.", "identifiant interne")

    def test_mention_fichier_non_publie(self):
        self.echoue("Read PLAN_INTERNE.md for details.", "fichier non publié")

    def test_lien_fichier_exclu(self):
        self.echoue("See [status](../../../STATUS.md).", "exclu de l'export public")

    def test_lien_fichier_hors_git(self):
        (self.d.racine / "brouillon.md").write_text("x\n", encoding="utf-8")
        self.echoue("See [draft](../../../brouillon.md).", "non suivi par git")

    def test_extrait_divergent(self):
        page = self.d.racine / "docs" / "sdk" / "en" / "rust.md"
        page.write_text(page.read_text(encoding="utf-8").replace("    7\n", "    8\n"),
                        encoding="utf-8")
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 1, sortie)
        self.assertIn("extrait différent", sortie)

    def remplace(self, rel, avant, apres):
        f = self.d.racine / rel
        f.write_text(f.read_text(encoding="utf-8").replace(avant, apres), encoding="utf-8")

    def test_table_chemin_deplace(self):
        self.remplace("docs/sdk/paths.json", '"examples/demo"', '"examples/ailleurs"')
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 1, sortie)
        self.assertIn("« demo » : examples/ailleurs absent du dépôt", sortie)

    def test_table_cle_inconnue(self):
        self.remplace("docs/sdk/status.json", '"paths": ["demo"]', '"paths": ["autre"]')
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 1, sortie)
        self.assertIn("chemin « autre » absent de paths.json", sortie)

    def test_chemin_cite_absent(self):
        self.echoue("The code is in `examples/demo/disparu.rs`.", "chemin cité absent du dépôt")

    def test_ref_inconnue(self):
        rc, sortie = self.d.controle("--ref", "nexistepas")
        self.assertEqual(rc, 2, sortie)

    def test_strict_refuse_not_run_et_site_absent(self):
        r = self.d.racine
        git(r, "checkout", "-q", "-b", "lot/attente")
        (r / "examples" / "demo" / "plus.rs").write_text(EXEMPLE, encoding="utf-8")
        git(r, "add", "-A")
        git(r, "commit", "-q", "-m", "branche")
        git(r, "checkout", "-q", "main")
        for langue in ("en", "fr"):
            self.d.ajoute("<!-- snippet: examples/demo/plus.rs#demo pending=\"lot/attente\" -->\n"
                          "```rust\n```", langue)
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.assertIn("2 extrait(s) NOT RUN", sortie)
        rc, sortie = self.d.controle("--strict")
        self.assertEqual(rc, 1, sortie)
        self.assertIn("source absente", sortie)
        self.assertIn("données du site absentes", sortie)


class Dep4(unittest.TestCase):
    """DEP-4 sur une copie des manifestes : conforme telle quelle, violée si l'exemple tire vq-rx."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="vq-dep4-")
        self.copie = Path(self.tmp.name)
        suivis = subprocess.run(["git", "-C", str(DEPOT), "ls-files", "*Cargo.toml", "Cargo.lock"],
                                capture_output=True, text=True, check=True).stdout.split()
        for rel in suivis:
            cible = self.copie / rel
            cible.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(DEPOT / rel, cible)

    def tearDown(self):
        self.tmp.cleanup()

    def dep4(self):
        p = subprocess.run(PY + [str(ICI / "check_deps.py"), "--racine", str(self.copie),
                                 "--strict", "--regles", "DEP-4"],
                           capture_output=True, text=True, encoding="utf-8")
        return p.returncode, p.stdout + p.stderr

    def test_copie_conforme(self):
        rc, sortie = self.dep4()
        self.assertEqual(rc, 0, sortie)

    def test_copie_violee(self):
        manifeste = self.copie / "examples" / "rust" / "Cargo.toml"
        texte = manifeste.read_text(encoding="utf-8")
        texte = texte.replace("[dependencies]\n",
                              "[dependencies]\nvq-rx = { path = \"../../crates/rx\" }\n", 1)
        manifeste.write_text(texte, encoding="utf-8")
        rc, sortie = self.dep4()
        self.assertEqual(rc, 1, sortie)
        self.assertIn("vq-rx", sortie)


if __name__ == "__main__":
    unittest.main(verbosity=2)
