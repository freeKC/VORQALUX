#!/usr/bin/env python3
"""Essais du contrôle des lettres de lecteur en dur `tools/check_chemins_essais.py` (TEST).

Faux dépôt git construit dans un dossier temporaire : un témoin par exemption de la table
EXEMPTIONS, et un code Rust de base qui doit passer (lettres de lecteur dans des commentaires et
des commentaires de documentation, `http://`, durées de vie, caractère littéral `'"'`,
commentaire bloc imbriqué, fichier hors de `crates/`, `apps/` et `examples/`). Chaque retour du
défaut fait échouer le contrôle (code 1) avec le fichier, la ligne et le littéral : chaîne
simple, barre oblique inverse échappée, chaîne brute avec et sans `#`, chaîne d'octets, lettre
minuscule, lettre au milieu d'une chaîne, module `#[cfg(test)]` d'un `src/` (la mutation M7 de
la relecture : chemin d'avant la règle rétabli dans `framedump.rs`), aides communes d'un dossier
`tests/` (M8), code de production d'une application, chaîne qui suit un caractère `'"'`.
Exemption sans effet, littéral exempté dans un autre fichier, contrôle à vide : échec. Dossier
qui n'est pas un dépôt git : code 2.

Lancement : `python tools/test_check_chemins_essais.py` (étape bloquante
`test_check_chemins_essais` de `tools/ci.sh`). Bibliothèque standard et git seulement.
"""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ICI = Path(__file__).resolve().parent
PY = [sys.executable, "-I", "-B", "-X", "utf8"]
# Lettre de lecteur composée à l'exécution, pour lisibilité des cas ci-dessous.
D = "D" + ":"

BASE = """//! Documentation : `D:/dev/VORQALUX/work` est cité ici sans être écrit.
/* bloc /* imbriqué */ "D:/dans/un/commentaire" */
use std::path::PathBuf;

/// Exemple : `C:\\\\Users` dans un commentaire de documentation.
pub fn lien<'a>(x: &'a str) -> &'a str {
    let _q = '"'; // "D:/apres/un/caractere/dans/un/commentaire"
    let _u = "https://example.com/page";
    let _c = 'x';
    x
}

pub fn dossier() -> PathBuf {
    std::env::temp_dir().join("vq")
}
"""


def git(racine, *args):
    subprocess.run(["git", "-C", str(racine), *args], check=True, capture_output=True)


def temoins():
    sys.path.insert(0, str(ICI))
    try:
        import check_chemins_essais as c
    finally:
        sys.path.pop(0)
    fichiers = {}
    for rel, texte, _ in c.EXEMPTIONS:
        fichiers[rel] = fichiers.get(rel, "") + f'pub fn t() {{ let _ = r#"{texte}"#; }}\n'
    return fichiers


class FauxDepot:
    def __init__(self):
        self.tmp = tempfile.TemporaryDirectory(prefix="vq-check-chemins-")
        self.racine = Path(self.tmp.name) / "depot"
        fichiers = temoins()
        fichiers |= {
            "tools/check_chemins_essais.py":
                (ICI / "check_chemins_essais.py").read_text(encoding="utf-8"),
            "crates/a/src/lib.rs": BASE,
            "crates/a/tests/t.rs": "#[test]\nfn t() {}\n",
            "research/hors_champ.rs": f'fn f() {{ let _ = "{D}/hors/champ"; }}\n',
        }
        for rel, texte in fichiers.items():
            self.nouveau(rel, texte, ajouter=False)
        git(self.racine, "init", "-q", "-b", "main")
        git(self.racine, "add", "-A")

    def nouveau(self, rel, texte, ajouter=True):
        f = self.racine / rel
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(texte, encoding="utf-8")
        if ajouter:
            git(self.racine, "add", rel)

    def ajoute(self, rel, texte):
        f = self.racine / rel
        f.write_text(f.read_text(encoding="utf-8") + texte, encoding="utf-8")

    def retire(self, rel):
        git(self.racine, "rm", "-q", "-f", rel)

    def controle(self, racine=None):
        p = subprocess.run(PY + [str(self.racine / "tools" / "check_chemins_essais.py"),
                                 "--racine", str(racine or self.racine)],
                           capture_output=True, text=True, encoding="utf-8")
        return p.returncode, p.stdout + p.stderr

    def fin(self):
        self.tmp.cleanup()


class ControleCheminsEssais(unittest.TestCase):
    def setUp(self):
        self.d = FauxDepot()

    def tearDown(self):
        self.d.fin()

    def echoue(self, *attendus):
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 1, sortie)
        for a in attendus:
            self.assertIn(a, sortie)
        return sortie

    def test_base_passe(self):
        rc, sortie = self.d.controle()
        self.assertEqual(rc, 0, sortie)
        self.assertIn("check_chemins_essais : tout passe", sortie)
        self.assertIn("littéraux exemptés : 7", sortie)

    def test_chaine_simple_dans_un_essai(self):
        self.d.ajoute("crates/a/tests/t.rs", f'fn d() -> &\'static str {{ "{D}/x" }}\n')
        self.echoue(f"crates/a/tests/t.rs:3 : lettre de lecteur en dur « {D}/x »")

    def test_barre_inverse_echappee(self):
        self.d.ajoute("crates/a/tests/t.rs", 'fn d() -> &\'static str { "C:\\\\x" }\n')
        self.echoue("crates/a/tests/t.rs:3 : lettre de lecteur en dur « C:\\\\x »")

    def test_chaines_brutes_et_octets(self):
        self.d.ajoute("crates/a/tests/t.rs",
                      'const A: &str = r"C:\\x";\n'
                      f'const B: &str = r#"{D}/y"#;\n'
                      f'const C: &[u8] = b"{D}/z";\n')
        self.echoue("t.rs:3 : lettre de lecteur en dur « C:\\x »",
                    f"t.rs:4 : lettre de lecteur en dur « {D}/y »",
                    f"t.rs:5 : lettre de lecteur en dur « {D}/z »")

    def test_chaine_brute_finie_par_une_barre_inverse(self):
        # Lue comme une chaîne simple, `r"\"` avalerait son guillemet final et cacherait la
        # chaîne suivante.
        self.d.ajoute("crates/a/tests/t.rs",
                      f'const A: &str = r"\\"; const B: &str = "{D}/x";\n')
        self.echoue(f"crates/a/tests/t.rs:3 : lettre de lecteur en dur « {D}/x »")

    def test_minuscule_et_milieu_de_chaine(self):
        self.d.ajoute("crates/a/tests/t.rs",
                      'const A: &str = "d:/x";\nconst B: &str = "--sortie=E:/y";\n')
        self.echoue("t.rs:3 : lettre de lecteur en dur « d:/x »",
                    "t.rs:4 : lettre de lecteur en dur « --sortie=E:/y »")

    def test_module_d_essai_d_un_src_mutation_m7(self):
        self.d.ajoute("crates/a/src/lib.rs",
                      "\n#[cfg(test)]\nmod tests {\n    fn tmp() -> std::path::PathBuf {\n"
                      f'        std::path::PathBuf::from("{D}/dev/VORQALUX/work/ffi-tests")\n'
                      "    }\n}\n")
        self.echoue(f"crates/a/src/lib.rs:20 : lettre de lecteur en dur "
                    f"« {D}/dev/VORQALUX/work/ffi-tests »")

    def test_aides_communes_d_un_dossier_tests_mutation_m8(self):
        self.d.nouveau("crates/ffi/tests/common/mod.rs",
                       "pub fn base() -> std::path::PathBuf {\n"
                       "    std::env::var_os(\"VQ_TEST_TMP\").map(Into::into)\n"
                       f'        .unwrap_or_else(|| "{D}/dev/VORQALUX/work/ffi-tests".into())\n}}\n')
        self.echoue("crates/ffi/tests/common/mod.rs:3 : lettre de lecteur en dur")

    def test_code_de_production_d_une_application(self):
        self.d.nouveau("apps/b/src/main.rs", f'fn main() {{ let _ = "{D}/sortie"; }}\n')
        self.echoue(f"apps/b/src/main.rs:1 : lettre de lecteur en dur « {D}/sortie »")

    def test_chaine_apres_un_caractere_guillemet(self):
        self.d.ajoute("crates/a/tests/t.rs", f'fn q() {{ let _q = \'"\'; let _s = "{D}/x"; }}\n')
        self.echoue(f"crates/a/tests/t.rs:3 : lettre de lecteur en dur « {D}/x »")

    def test_ligne_juste_apres_une_chaine_sur_plusieurs_lignes(self):
        self.d.ajoute("crates/a/tests/t.rs", f'const T: &str = "un\ndeux\ntrois";\nconst U: &str = "{D}/x";\n')
        self.echoue(f"crates/a/tests/t.rs:6 : lettre de lecteur en dur « {D}/x »")

    def test_exemption_sans_effet(self):
        self.d.retire("crates/content/tests/sanitize.rs")
        self.echoue("exemption sans effet : crates/content/tests/sanitize.rs")

    def test_litteral_exempte_ailleurs(self):
        self.d.ajoute("crates/a/tests/t.rs", 'const A: &str = "Z:/n_existe/pas.bin";\n')
        self.echoue("crates/a/tests/t.rs:3 : lettre de lecteur en dur « Z:/n_existe/pas.bin »")

    def test_controle_a_vide(self):
        git(self.d.racine, "rm", "-q", "-r", "--cached", "crates", "apps")
        self.echoue("contrôle à vide", "exemption sans effet")

    def test_entree_illisible(self):
        with tempfile.TemporaryDirectory(prefix="vq-check-chemins-vide-") as vide:
            rc, sortie = self.d.controle(Path(vide))
        self.assertEqual(rc, 2, sortie)
        self.assertIn("entrée illisible", sortie)


if __name__ == "__main__":
    unittest.main(verbosity=2)
