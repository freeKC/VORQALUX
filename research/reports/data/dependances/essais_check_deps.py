#!/usr/bin/env python3
"""Essais (TEST) de tools/check_deps.py sur des workspaces Cargo simulés.

Chaque essai construit un petit workspace dans un dossier temporaire (hors du dépôt : seuls des
Cargo.toml et des fichiers .rs, jamais de Cargo.lock), lance l'outil par
`python -I -B -X utf8 tools/check_deps.py --racine <dossier>` et contrôle sa sortie JSON et son
code de retour. Rien n'est compilé, cargo n'est jamais lancé (`--cargo` pointe vers un
exécutable absent). La sortie de ce script ne contient aucun chemin : elle est archivée telle
quelle dans essais_check_deps.txt.

Usage, depuis la racine du dépôt :
    python -I -B -X utf8 docs/reports/data/dependances/essais_check_deps.py
Code de retour : 0 si tous les essais passent, 1 sinon.
"""

import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

RACINE_DEPOT = Path(__file__).resolve().parents[4]
OUTIL = RACINE_DEPOT / "tools" / "check_deps.py"
CARGO_ABSENT = "cargo-absent-pour-essai"

RESULTATS = []


def verifier(nom, condition, detail=""):
    RESULTATS.append(bool(condition))
    etat = "OK   " if condition else "ÉCHEC"
    print(f"{etat} {nom}" + (f" : {detail}" if detail and not condition else ""))


def ecrire_workspace(racine, paquets, sources=None):
    """paquets : {dossier: (nom, [dossiers normaux], [dossiers dev])}."""
    membres = sorted(paquets)
    (racine / "Cargo.toml").write_text(
        "[workspace]\nresolver = \"2\"\nmembers = [" + ", ".join(f'"{m}"' for m in membres)
        + "]\n", encoding="utf-8", newline="\n")
    for d, (nom, normales, dev) in paquets.items():
        (racine / d / "src").mkdir(parents=True, exist_ok=True)
        lignes = ["[package]", f'name = "{nom}"', 'version = "0.1.0"', 'edition = "2021"', "",
                  "[dependencies]"]
        for c in normales:
            rel = Path(os.path.relpath(racine / c, racine / d)).as_posix()
            lignes.append(f'{paquets[c][0]} = {{ path = "{rel}" }}')
        if dev:
            lignes += ["", "[dev-dependencies]"]
            for c in dev:
                rel = Path(os.path.relpath(racine / c, racine / d)).as_posix()
                lignes.append(f'{paquets[c][0]} = {{ path = "{rel}" }}')
        (racine / d / "Cargo.toml").write_text("\n".join(lignes) + "\n", encoding="utf-8",
                                               newline="\n")
        (racine / d / "src" / "lib.rs").write_text("", encoding="utf-8", newline="\n")
    for chemin, texte in (sources or {}).items():
        (racine / chemin).parent.mkdir(parents=True, exist_ok=True)
        (racine / chemin).write_text(texte, encoding="utf-8", newline="\n")


def lancer(racine, *args):
    r = subprocess.run([sys.executable, "-I", "-B", "-X", "utf8", str(OUTIL), "--racine",
                        str(racine), "--cargo", CARGO_ABSENT, *args],
                       capture_output=True, text=True, encoding="utf-8", errors="replace")
    doc = None
    if r.returncode in (0, 1) and "--format" in args and "json" in args:
        doc = json.loads(r.stdout)
    # Messages d'erreur rendus sans le chemin du dossier temporaire.
    err = r.stderr.replace(str(racine), "<tmp>").replace(racine.as_posix(), "<tmp>").strip()
    return r.returncode, doc, err


def constats(doc, regle, statut=None):
    return [c for c in doc["regles"][regle]["constats"] if statut is None or c["statut"] == statut]


def paires(cs):
    return sorted(f"{c['racine']} → {c['cible']}" for c in cs)


# Workspace de base, à l'image du graphe présent (noms réels, sources vides).
BASE = {
    "crates/wire": ("vq-wire", [], []),
    "crates/phy": ("vq-phy", ["crates/wire"], []),
    "crates/fast": ("vq-fast", ["crates/phy", "crates/wire"], []),
    "crates/sched": ("vq-sched", ["crates/fast", "crates/phy", "crates/wire"], []),
    "crates/rx": ("vq-rx", ["crates/fast", "crates/wire"], ["crates/sched"]),
    "crates/ffi": ("vq-ffi", ["crates/fast", "crates/phy", "crates/rx", "crates/wire"],
                   ["crates/sched"]),
    "apps/desktop": ("vorqalux-tx", ["crates/sched", "crates/fast", "crates/phy",
                                     "crates/wire"], []),
}


def essai_etat_present(tmp):
    print("\n# A. État présent simplifié (paquet de apps/desktop nommé vorqalux-tx)")
    ecrire_workspace(tmp, BASE)
    code, doc, _ = lancer(tmp, "--format", "json")
    r1 = doc["regles"]["DEP-1"]
    verifier("A1 apps/desktop retenue comme racine DEP-1",
             "apps/desktop" in [r["dossier"] for r in r1["racines"]])
    verifier("A2 4 violations DEP-1", r1["violations"] == 4, str(r1["violations"]))
    app = [c for c in constats(doc, "DEP-1", "violation") if c["racine_dossier"] == "apps/desktop"]
    verifier("A3 violations de l'application : sortie du périmètre MIG-1b, levée OUVERT",
             app and all(c["sortie_du_perimetre"]["etape"] == "MIG-1b"
                         and c["levee_complete"] == "aucune étape du plan : OUVERT"
                         for c in app))
    code, _, _ = lancer(tmp, "--strict", "--regles", "DEP-1,DEP-2")
    verifier("A4 --strict --regles DEP-1,DEP-2 rend 1", code == 1, str(code))
    adm = {c["racine_dossier"] + " " + c["cible"]: c["note"]
           for c in constats(doc, "DEP-2", "admis")}
    verifier("A5 motif propre à vq-ffi → vq-fast (Ff1Realtime, pas crates/rx/src/ff1.rs)",
             "Ff1Realtime" in adm.get("crates/ffi vq-fast", "")
             and "crates/rx/src/ff1.rs" not in adm.get("crates/ffi vq-fast", ""))
    verifier("A6 motif de vq-rx → vq-fast cite crates/rx/src/ff1.rs",
             "crates/rx/src/ff1.rs" in adm.get("crates/rx vq-fast", ""))
    d4 = constats(doc, "DEP-4", "violation")
    verifier("A7 DEP-4 : 3 violations de l'application, levée OUVERT",
             len(d4) == 3 and all(c["levee_complete"] == "aucune étape du plan : OUVERT"
                                  for c in d4), paires(d4))


def essai_apres_mig1b(tmp):
    print("\n# B. Après MIG-1b seul (paquet renommé, façade vorqalux-tx → vq-sched)")
    ws = dict(BASE)
    ws["apps/desktop"] = ("vorqalux-desktop", BASE["apps/desktop"][1], [])
    ws["crates/tx"] = ("vorqalux-tx", ["crates/sched"], [])
    ecrire_workspace(tmp, ws)
    code, doc, _ = lancer(tmp, "--format", "json")
    r1 = doc["regles"]["DEP-1"]
    verifier("B1 apps/desktop écartée des racines DEP-1",
             "apps/desktop" not in [r["dossier"] for r in r1["racines"]]
             and [r["dossier"] for r in r1["racines_ecartees"]] == ["apps/desktop"])
    verifier("B2 façade crates/tx retenue",
             [r["dossier"] for r in r1["racines"] if r["nature"] == "façade"] == ["crates/tx"])
    verifier("B3 violations DEP-1 : façade et vq-sched → vq-fast, vq-phy",
             paires(constats(doc, "DEP-1", "violation"))
             == ["vorqalux-tx → vq-fast", "vorqalux-tx → vq-phy", "vq-sched → vq-fast",
                 "vq-sched → vq-phy"], paires(constats(doc, "DEP-1", "violation")))
    code, _, _ = lancer(tmp, "--strict", "--regles", "DEP-1,DEP-2")
    verifier("B4 --strict --regles DEP-1,DEP-2 rend 1 (MIG-4 et MIG-5 pas faits)", code == 1)


def essai_apres_mig5(tmp):
    print("\n# C. Après MIG-1b, MIG-4 et MIG-5 (vq-sched sans vq-fast ni vq-phy)")
    ws = dict(BASE)
    ws["apps/desktop"] = ("vorqalux-desktop", BASE["apps/desktop"][1], [])
    ws["crates/tx"] = ("vorqalux-tx", ["crates/sched"], [])
    ws["crates/sched"] = ("vq-sched", ["crates/wire"], [])
    ecrire_workspace(tmp, ws)
    code, doc, _ = lancer(tmp, "--format", "json")
    verifier("C1 DEP-1 conforme", doc["regles"]["DEP-1"]["violations"] == 0,
             paires(constats(doc, "DEP-1", "violation")))
    code, _, _ = lancer(tmp, "--strict", "--regles", "DEP-1,DEP-2")
    verifier("C2 --strict --regles DEP-1,DEP-2 rend 0 (commande prévue pour MIG-6)", code == 0,
             str(code))
    d4 = constats(doc, "DEP-4", "violation")
    verifier("C3 les arêtes de l'application relèvent de DEP-4 (3 violations, OUVERT)",
             paires(d4) == ["vorqalux-desktop → vq-fast", "vorqalux-desktop → vq-phy",
                            "vorqalux-desktop → vq-sched"]
             and all(c["levee_complete"] == "aucune étape du plan : OUVERT" for c in d4),
             paires(d4))
    code, _, _ = lancer(tmp, "--strict")
    verifier("C4 --strict (toutes règles) rend 1 à cause de DEP-4", code == 1)


def essai_facade_fautive(tmp):
    print("\n# D. Façade vorqalux-tx qui dépend de vq-rx")
    ws = dict(BASE)
    ws["apps/desktop"] = ("vorqalux-desktop", [], [])
    ws["crates/sched"] = ("vq-sched", ["crates/wire"], [])
    ws["crates/tx"] = ("vorqalux-tx", ["crates/sched", "crates/rx"], [])
    ecrire_workspace(tmp, ws)
    code, doc, _ = lancer(tmp, "--format", "json", "--regles", "DEP-1")
    verifier("D1 violation vorqalux-tx → vq-rx signalée",
             "vorqalux-tx → vq-rx" in paires(constats(doc, "DEP-1", "violation")))
    code, _, _ = lancer(tmp, "--strict", "--regles", "DEP-1,DEP-2")
    verifier("D2 --strict --regles DEP-1,DEP-2 rend 1", code == 1)


EXTRAIT = """\
use std::time::Instant;
// Instant::now() dans un commentaire
/* bloc /* imbriqué */ Instant::now() */
pub fn reel() -> u64 {
    let c = '{';
    let s = r#"chaîne brute Instant::now() }"#;
    let _ = (c, s);
    let t = Instant::now();
    t.elapsed().as_nanos() as u64
}
pub fn duree<'a>(x: &'a str) -> &'a str { x }
#[cfg(test)]
mod tests {
    #[test]
    fn t() { let _ = std::time::Instant::now(); }
}
#[cfg(test)] mod autre;
"""


def essai_nettoyage(tmp):
    print("\n# E. Nettoyage des sources (DEP-3) sur un extrait construit à la main")
    ws = {"crates/wire": ("vq-wire", [], [])}
    ecrire_workspace(tmp, ws, {"crates/wire/src/lib.rs": EXTRAIT,
                               "crates/wire/src/autre.rs": "pub fn f() { let _ = "
                                                           "std::time::Instant::now(); }\n"})
    code, doc, _ = lancer(tmp, "--format", "json", "--regles", "DEP-3")
    h = [c for c in doc["regles"]["DEP-3"]["constats"] if c["categorie"] == "horloge"]
    viol = [c for c in h if c["statut"] == "violation"]
    excl = [c for c in h if c["statut"] == "exclu-test"]
    verifier("E1 une seule ligne en violation, la ligne 8 (code réel)",
             len(viol) == 1 and [(o["fichier"], o["ligne"]) for o in viol[0]["occurrences"]]
             == [("crates/wire/src/lib.rs", 8)], json.dumps(viol, ensure_ascii=False))
    verifier("E2 deux lignes exclues comme test (module en ligne, module externe autre.rs)",
             len(excl) == 1 and sorted(o["fichier"] for o in excl[0]["occurrences"])
             == ["crates/wire/src/autre.rs", "crates/wire/src/lib.rs"],
             json.dumps(excl, ensure_ascii=False))


def essai_regles(tmp):
    print("\n# F. Validation de --regles")
    ecrire_workspace(tmp, {"crates/wire": ("vq-wire", [], [])})
    for valeur, attendu in (("", 2), (" , ", 2), ("DEP-5", 2), ("DEP-9", 2), ("DEP-2,DEP-5", 0),
                            ("DEP-1", 0)):
        code, _, err = lancer(tmp, "--regles", valeur)
        verifier(f"F --regles {valeur!r} rend {attendu}", code == attendu, f"{code} {err}")


def essai_outil_de_recherche(tmp):
    print("\n# H. CLI de recherche apps/cli hors du champ de DEP-4 (décision du 2026-12-11)")
    ws = dict(BASE)
    ws["apps/desktop"] = ("vorqalux-desktop", ["crates/tx"], [])
    ws["crates/sched"] = ("vq-sched", ["crates/wire"], [])
    ws["crates/tx"] = ("vorqalux-tx", ["crates/sched"], [])
    ws["apps/cli"] = ("vorqalux", ["crates/sched", "crates/rx", "crates/phy", "crates/wire"], [])
    ecrire_workspace(tmp, ws)
    code, doc, _ = lancer(tmp, "--format", "json", "--regles", "DEP-4")
    r4 = doc["regles"]["DEP-4"]
    verifier("H1 aucun constat DEP-4 pour apps/cli (ni violation, ni dérogation, ni remarque)",
             not [c for c in r4["constats"] if c["racine_dossier"] == "apps/cli"],
             paires(r4["constats"]))
    verifier("H2 apps/cli listée hors du champ (outil de recherche), absente des applications",
             [o["dossier"] for o in r4["hors_champ"]] == ["apps/cli"]
             and r4["hors_champ"][0]["statut"] == "outil de recherche"
             and "apps/cli" not in r4["applications"])
    verifier("H3 couche « outil » pour apps/cli",
             [p["couche"] for p in doc["paquets"] if p["dossier"] == "apps/cli"] == ["outil"])
    code, _, _ = lancer(tmp, "--strict", "--regles", "DEP-4")
    verifier("H4 --strict --regles DEP-4 rend 0 (application de bureau sur la façade seule)",
             code == 0, str(code))
    ws["apps/autre"] = ("autre-app", ["crates/sched"], [])
    ecrire_workspace(tmp, ws)
    code, doc, _ = lancer(tmp, "--format", "json", "--regles", "DEP-4")
    verifier("H5 une autre application vers vq-sched reste une violation DEP-4",
             paires(constats(doc, "DEP-4", "violation")) == ["autre-app → vq-sched"],
             paires(constats(doc, "DEP-4", "violation")))


def essai_apres_mig8d(tmp):
    print("\n# I. Après MIG-8d et A15 voie 1 (application de bureau sur les deux façades)")
    ws = dict(BASE)
    ws["crates/sched"] = ("vq-sched", ["crates/wire"], [])
    ws["crates/tx"] = ("vorqalux-tx", ["crates/sched", "crates/wire"], [])
    ws["crates/vorqalux-rx"] = ("vorqalux-rx", ["crates/rx", "crates/phy", "crates/fast",
                                                "crates/wire"], [])
    ws["apps/desktop"] = ("vorqalux-desktop", ["crates/tx", "crates/vorqalux-rx"],
                          ["crates/fast", "crates/sched"])
    ecrire_workspace(tmp, ws)
    code, doc, _ = lancer(tmp, "--format", "json")
    d4 = [c for c in doc["regles"]["DEP-4"]["constats"] if c["racine_dossier"] == "apps/desktop"]
    verifier("I1 aucun constat DEP-4 pour l'application de bureau (façades seules, vq-fast et "
             "vq-sched en dépendances de développement)", not d4, paires(d4))
    verifier("I2 DEP-1 conforme : la réception de l'auto-test n'entre pas dans le graphe de la "
             "façade vorqalux-tx", doc["regles"]["DEP-1"]["violations"] == 0,
             str(doc["regles"]["DEP-1"]["violations"]))
    code, _, _ = lancer(tmp, "--strict", "--regles", "DEP-1,DEP-2,DEP-4")
    verifier("I3 --strict --regles DEP-1,DEP-2,DEP-4 rend 0", code == 0, str(code))


# Extrait du rendu FF1 après MIG-9a : zones sous feature admise (use, champ, membre
# d'initialisation, fonction, if/else, let, bloc), zone `not(...)` non exclue, feature non admise.
EXTRAIT_FEATURES = """\
#[cfg(feature = "timing")]
use std::time::Instant;
#[cfg(feature = "rayon")]
use rayon::prelude::*;
pub struct R {
    #[cfg(feature = "rayon")]
    pool: Option<std::sync::Arc<rayon::ThreadPool>>,
    v: Vec<u8>,
}
pub fn fuite() -> u64 { let t = std::time::Instant::now(); t.elapsed().as_nanos() as u64 }
impl R {
    pub fn new() -> R {
        R {
            #[cfg(feature = "rayon")]
            pool: None,
            v: Vec::new(),
        }
    }
    #[cfg(feature = "rayon")]
    pub fn pool(&mut self, p: Option<std::sync::Arc<rayon::ThreadPool>>) { self.pool = p; }
    pub fn go(&mut self, par: bool) {
        #[cfg(feature = "timing")]
        let t0 = Instant::now();
        #[cfg(feature = "rayon")]
        if par {
            self.v.par_iter_mut().for_each(|x| *x += 1);
        } else {
            self.v.iter_mut().for_each(|x| *x += 1);
        }
        #[cfg(not(feature = "rayon"))]
        {
            self.v.iter_mut().for_each(|x| *x += 1);
        }
        #[cfg(feature = "timing")]
        {
            let _ = t0.elapsed();
        }
        let _ = std::time::Instant::now();
        #[cfg(feature = "autre")]
        let _ = std::time::Instant::now();
    }
}
"""


def essai_features_mig9a(tmp):
    print("\n# J. Features admises par DEP-3 (MIG-9a) : sources et dépendance facultative")
    manifeste = ('[package]\nname = "vq-ff1"\nversion = "0.1.0"\nedition = "2021"\n\n'
                 '[dependencies]\nrayon = { version = "=1.12.0", optional = true }\n\n'
                 '[features]\ndefault = ["rayon", "timing"]\nrayon = ["dep:rayon"]\n'
                 'timing = []\n')
    autre = ('[package]\nname = "vq-phy"\nversion = "0.1.0"\nedition = "2021"\n\n'
             '[dependencies]\nrayon = { version = "=1.12.0", optional = true }\n\n'
             '[features]\ndefault = ["calcul"]\ncalcul = ["dep:rayon"]\n')
    ws = {"crates/vq-ff1": ("vq-ff1", [], []), "crates/phy": ("vq-phy", [], [])}
    ecrire_workspace(tmp, ws, {"crates/vq-ff1/src/lib.rs": EXTRAIT_FEATURES,
                               "crates/vq-ff1/Cargo.toml": manifeste,
                               "crates/phy/Cargo.toml": autre})
    code, doc, _ = lancer(tmp, "--format", "json", "--regles", "DEP-3")
    cs = doc["regles"]["DEP-3"]["constats"]

    def lignes(racine, cat, statut):
        return sorted(o["ligne"] for c in cs if c["racine"] == racine and c["categorie"] == cat
                      and c["statut"] == statut for o in c["occurrences"])
    verifier("J1 horloge sous feature timing exclue (let l. 23 seulement)",
             lignes("vq-ff1", "horloge", "exclu-feature:timing") == [23],
             str(lignes("vq-ff1", "horloge", "exclu-feature:timing")))
    verifier("J2 horloge hors feature admise en violation : fonction suivant le champ (l. 10), "
             "appel nu (l. 38), feature non admise (l. 40)",
             lignes("vq-ff1", "horloge", "violation") == [10, 38, 40],
             str(lignes("vq-ff1", "horloge", "violation")))
    verifier("J3 rayon sous feature rayon exclu (use, champ, fonction, branche parallèle)",
             lignes("vq-ff1", "rayon", "exclu-feature:rayon") == [4, 7, 20, 26],
             str(lignes("vq-ff1", "rayon", "exclu-feature:rayon")))
    verifier("J4 aucune violation rayon (le else et le bloc not(...) sont séquentiels)",
             lignes("vq-ff1", "rayon", "violation") == [],
             str(lignes("vq-ff1", "rayon", "violation")))
    verifier("J5 dépendance rayon facultative activée par la seule feature rayon : exclue",
             lignes("vq-ff1", "dépendance rayon", "exclu-feature:rayon") == [7],
             str([(c["racine"], c["categorie"], c["statut"]) for c in cs]))
    verifier("J6 dépendance rayon activée par défaut par une feature non admise : violation",
             lignes("vq-phy", "dépendance rayon", "violation") == [7],
             str([(c["racine"], c["categorie"], c["statut"]) for c in cs]))


def arbre_cargo(ws, sep):
    """Sortie de `cargo tree --workspace --prefix depth -f "{p}"` simulée (racine <racine>)."""
    lignes, vus = [], set()

    def noeud(d, prof):
        chemin = "<racine>" + sep + d.replace("/", sep)
        deja = d in vus
        lignes.append(f"{prof}{ws[d][0]} v0.1.0 ({chemin})" + (" (*)" if deja else ""))
        if deja:
            return
        vus.add(d)
        for c in sorted(ws[d][1], key=lambda x: ws[x][0]):
            noeud(c, prof + 1)
    for d in sorted(ws, key=lambda x: ws[x][0]):
        noeud(d, 0)
        lignes.append("")
    return "\n".join(lignes) + "\n"


def essai_cargo_tree(tmp):
    print("\n# G. cargo tree : refus hors racine du dépôt, relecture tous séparateurs")
    ecrire_workspace(tmp, BASE)
    code, _, err = lancer(tmp, "--cargo-tree")
    verifier("G1 --cargo-tree refusé hors dépôt git (code 2, cargo non lancé)",
             code == 2 and "dépôt git" in err, f"{code} {err}")
    for sep, nom in (("\\", "barres inverses"), ("/", "barres obliques")):
        f = tmp / f"arbre_{'inv' if sep == chr(92) else 'obl'}.txt"
        f.write_text("# commande : cargo tree (simulé)\n# version_cargo : essai\n"
                     + arbre_cargo(BASE, sep), encoding="utf-8", newline="\n")
        code, doc, err = lancer(tmp, "--cargo-tree-depuis", str(f), "--format", "json")
        ct = doc["cargo_tree"] if doc else {}
        verifier(f"G2 relecture avec {nom} : arêtes identiques, en-tête relu",
                 code == 0 and ct.get("identiques") is True
                 and ct.get("commande") == "cargo tree (simulé)"
                 and ct.get("version_cargo") == "essai",
                 json.dumps(ct, ensure_ascii=False))


def main():
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    print("Essais de tools/check_deps.py sur des workspaces simulés (TEST)")
    for essai in (essai_etat_present, essai_apres_mig1b, essai_apres_mig5, essai_facade_fautive,
                  essai_nettoyage, essai_regles, essai_cargo_tree, essai_outil_de_recherche,
                  essai_apres_mig8d, essai_features_mig9a):
        with tempfile.TemporaryDirectory(prefix="vq_check_deps_") as d:
            essai(Path(d))
    n, ok = len(RESULTATS), sum(RESULTATS)
    print(f"\nBilan : {ok} / {n} contrôles passés")
    return 0 if ok == n else 1


if __name__ == "__main__":
    sys.exit(main())
