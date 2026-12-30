#!/usr/bin/env python3
"""Essais de tools/maven_central.py (TEST, sans réseau ni Gradle) sur un faux lot.

Le faux lot a la forme attendue par le contrôle, avec des bibliothèques réduites à leur en-tête ELF et des
classes réduites à leur en-tête. Il passe tel quel ; chaque altération fait échouer le contrôle, avec le message
attendu (celles des deux relectures du 2026-12-30 comprises) ; l'archive exige un essai réussi de ces mêmes
fichiers et les cinq signatures, d'une seule clé, n'emporte que les fichiers du portail et n'écrase rien. Les
signatures sont fausses : leur contrôle par gpg est remplacé, sauf dans l'essai qui le vise, avec un trousseau
jetable. Les références du dépôt (bibliothèques, avis, commit) sont celles du faux lot. Le journal de l'essai sur
appareil est lu de même.

Lancement : `python tools/test_maven_central.py` (étape bloquante `test_maven_central` de tools/ci.sh).
"""

import hashlib
import io
import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import maven_central as m  # noqa: E402

V = "9.8.7"
COMMIT = "c0" * 20
B = f"{m.ARTEFACT}-{V}"
PROPRIETES = "META-INF/com/android/build/gradle/aar-metadata.properties"
SO = "jni/arm64-v8a/libvorqalux_rx.so"
RECEPTEUR = "com/vorqalux/sdk/VorqaluxReceiver.class"


def pom():
    """POM de la forme attendue, éléments imbriqués selon leurs chemins."""
    lignes, ouverts = [], []
    for chemin, valeur in m.POM:
        *parents, nom = chemin.split("/")
        while ouverts != parents[:len(ouverts)]:
            lignes.append(f"</{ouverts.pop()}>")
        for x in parents[len(ouverts):]:
            lignes.append(f"<{x}>")
            ouverts.append(x)
        lignes.append(f"<{nom}>{valeur.replace('{version}', V).replace('{commit}', COMMIT)}</{nom}>")
    lignes += [f"</{x}>" for x in reversed(ouverts)]
    return ('<project xmlns="http://maven.apache.org/POM/4.0.0">\n'
            "<!-- do_not_remove: published-with-gradle-metadata -->\n" + "\n".join(lignes) + "\n</project>\n")


def zippe(fichiers):
    b = io.BytesIO()
    with zipfile.ZipFile(b, "w") as z:
        for n, c in fichiers.items():
            z.writestr(n, c)
    return b.getvalue()


def classes():
    f = {n: b"\xca\xfe\xba\xbe" + struct.pack(">HH", 0, m.JAVA_17) + n.removesuffix(".class").encode()
         for n in m.classes_figees()}
    return {**f, m.MODULE_KOTLIN: b"\0\0\0\x03"}


def aar():
    std = b"notices de Rust"
    verrou = hashlib.sha256((m.DEPOT / "Cargo.lock").read_bytes()).hexdigest()
    avis = (f"Cargo.lock (SHA-256) : {verrou}\nCOPYRIGHT-library.html {hashlib.sha256(std).hexdigest()}\n"
            "8. libunwind (LLVM 21)\n")
    f = {n: b"" for n in m.AAR}
    f["AndroidManifest.xml"] = m.MANIFESTE_AAR
    f[PROPRIETES] = m.PROPRIETES_AAR
    f["classes.jar"] = zippe(classes())
    f["licenses/COPYRIGHT-library.html"] = std
    for s in ("rx", "tx"):
        f[f"licenses/THIRD_PARTY_NOTICES_vorqalux_{s}.txt"] = avis
        for abi, machine in m.MACHINES.items():
            f[f"jni/{abi}/libvorqalux_{s}.so"] = b"\x7fELF\x02" + bytes(13) + struct.pack("<H", machine)
    return f


def references():
    return {n: hashlib.sha256(c.encode() if isinstance(c, str) else c).hexdigest()
            for n, c in aar().items() if n.startswith(("jni/", "licenses/", "proguard"))}


class Lot(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(t.cleanup)
        self.lot = Path(t.name) / "lot"
        self.sortie = Path(t.name) / "portail.zip"
        self.dossier = self.lot / m.BASE / V
        self.dossier.mkdir(parents=True)
        base = m.SDK / "src/main/java"
        self.sources = {p.relative_to(base).as_posix(): p.read_bytes() for p in base.rglob("*.kt")}
        for nom, valeur in {"revision": lambda: COMMIT, "exiger_depot_public": lambda commit: None,
                            "references": references}.items():
            p = mock.patch.object(m, nom, valeur)
            p.start()
            self.addCleanup(p.stop)
        self.ecrire()

    def poser(self, nom, octets):
        (self.dossier / nom).write_bytes(octets)
        for s in m.SOMMES:
            (self.dossier / f"{nom}.{s}").write_text(hashlib.new(s, octets).hexdigest(), "ascii")

    def ecrire(self, contenu=None, texte_pom=None, javadoc=None, module=lambda j: None):
        """Lot entier ; `module` modifie les métadonnées Gradle, par ailleurs justes."""
        lot = {f"{B}.aar": zippe(contenu or aar()), f"{B}.pom": (texte_pom or pom()).encode(),
               f"{B}-sources.jar": zippe({"META-INF/MANIFEST.MF": "", **self.sources}),
               f"{B}-javadoc.jar": zippe(javadoc or {"META-INF/MANIFEST.MF": "",
                                                     "README.txt": "no generated API documentation"})}
        j = {**m.module_attendu(V, lot), "createdBy": {"gradle": {"version": "1"}}}
        module(j)
        for nom, octets in {**lot, f"{B}.module": json.dumps(j).encode()}.items():
            self.poser(nom, octets)

    def signer(self):
        for n in m.noms_a_signer(V):
            (self.dossier / f"{n}.asc").write_text("fausse signature", "ascii")

    def refuse(self, motif):
        with self.assertRaisesRegex(m.Refus, motif):
            m.verifier(self.lot)

    def test_le_faux_lot_passe(self):
        (self.lot / m.BASE / "maven-metadata.xml").write_text("<metadata/>")
        self.assertEqual(m.verifier(self.lot)[0], V)

    def test_fichiers(self):
        (self.dossier / "note.txt").write_text("x")
        self.refuse("étrangers")
        (self.dossier / "note.txt").unlink()
        (self.dossier / f"{B}.aar.sha1").write_text("0" * 40)
        self.refuse("sha1 : somme fausse")
        (self.dossier / f"{B}-javadoc.jar").unlink()
        self.refuse("absents")

    def test_version(self):
        self.dossier.rename(self.dossier.with_name("1.0.0-SNAPSHOT"))
        self.refuse("version 1.0.0-SNAPSHOT")
        (self.lot / m.BASE / "2.0.0").mkdir()
        self.refuse("une seule version")

    def test_pom(self):
        for a, b in (
            (f"<description>{m.DESCRIPTION}</description>", ""),
            ("<name>VORQALUX SDK for Android</name>", "<name> </name>"),
            ("<name>Apache-2.0</name>", "<name>MIT</name>"),
            (f"<version>{V}</version>", "<version>1.1.1</version>"),
            (COMMIT, "d0" * 20),
            ("2.2.10", "2.4.21"),
            ("<scope>compile</scope>", "<scope>test</scope>"),
            ("<connection>scm:git:https://github.com/freeKC/VORQALUX.git", "<connection>scm:git:https://example.com/x"),
            ("<dependencies>", "<repositories><repository><url>x</url></repository></repositories><dependencies>"),
            ("<dependencies>", "<repositories/><dependencies>"),
            ("<dependencies>", "<build><finalName>y</finalName></build><dependencies>"),
            ("</dependency>", "</dependency><dependency><artifactId>y</artifactId></dependency>"),
            ("published-with-gradle-metadata", "x"),
        ):
            with self.subTest(b):
                self.assertIn(a, pom())
                self.ecrire(texte_pom=pom().replace(a, b, 1))
                self.refuse("^POM : ")

    def test_metadonnees_gradle(self):
        def bibliotheques(j):
            return [v for v in j["variants"] if v["attributes"]["org.gradle.category"] == "library"]

        def chaque(**ajouts):
            return lambda j: [v.update(ajouts) for v in bibliotheques(j)]

        etrangere = {"group": "com.exemple", "module": "etranger", "version": {"requires": "1.0"}}
        recente = {"group": "org.jetbrains.kotlin", "module": "kotlin-stdlib", "version": {"requires": "2.4.21"}}
        for nom, altere in {
            "autre version": lambda j: j["component"].update(version="1.1.1"),
            "dépendance étrangère": lambda j: [v["dependencies"].append(etrangere) for v in bibliotheques(j)],
            "dépendance récente": chaque(dependencies=[recente]),
            "sans dépendance": lambda j: [v.pop("dependencies") for v in bibliotheques(j)],
            "contrainte récente": chaque(dependencyConstraints=[recente]),
            "contrainte étrangère": chaque(dependencyConstraints=[etrangere]),
            "strictly": lambda j: [v["dependencies"][0]["version"].update(strictly="2.4.21") for v in bibliotheques(j)],
            "rejects": lambda j: [v["dependencies"][0]["version"].update(rejects=["2.2.10"]) for v in bibliotheques(j)],
            "available-at": chaque(**{"available-at": {"url": "x.module", "group": "g", "module": "x"}}),
            "capacité": chaque(capabilities=[{"group": "com.exemple", "name": "x", "version": "99"}]),
            "attribut": lambda j: [v["attributes"].update({"org.jetbrains.kotlin.platform.type": "js"})
                                   for v in bibliotheques(j)],
            "sans attributs": chaque(attributes={}),
            "sans fichiers": lambda j: bibliotheques(j)[0].pop("files"),
            "empreinte": lambda j: bibliotheques(j)[0]["files"][0].update(sha256="0" * 64),
            "variante de plus": lambda j: j["variants"].append({"name": "x"}),
            "clé de plus": lambda j: j.update(autre=1),
            "createdBy": lambda j: j["createdBy"].update(machine="x"),
        }.items():
            with self.subTest(nom):
                self.ecrire(module=altere)
                self.refuse("^métadonnées Gradle : ")

    def test_aar(self):
        def manifeste(ajout):
            return m.MANIFESTE_AAR.replace("</manifest>", ajout + "</manifest>")

        bon = classes()
        for nom, valeur, motif in (
            (SO, None, "manquent"),
            ("licenses/NOTICE.txt", None, "manquent"),
            ("assets/secret.txt", b"", "en trop"),
            (SO, aar()["jni/x86_64/libvorqalux_rx.so"], "arm64-v8a"),
            (SO, aar()[SO] + b"x", "différent de l'original"),
            ("licenses/THIRD_PARTY_NOTICES_vorqalux_rx.txt", "vide", "différent de l'original"),
            ("licenses/COPYRIGHT-library.html", "autre", "différent de l'original"),
            ("proguard.txt", "# vide", "différent de l'original"),
            ("R.txt", "int string x 0x0", "R.txt"),
            (PROPRIETES, m.PROPRIETES_AAR.replace("=34", "=99"), "minCompileSdk=99"),
            (PROPRIETES, m.PROPRIETES_AAR + "\nforceCompileSdkPreview=X", "forceCompileSdkPreview"),
            ("AndroidManifest.xml", m.MANIFESTE_AAR.replace("26", "36"), "AndroidManifest"),
            ("AndroidManifest.xml", manifeste("<uses-permission/>"), "AndroidManifest"),
            ("AndroidManifest.xml", manifeste('<permission android:name="x"/>'), "AndroidManifest"),
            ("AndroidManifest.xml", manifeste('<uses-feature android:required="true"/>'), "AndroidManifest"),
            ("AndroidManifest.xml", manifeste('<application><provider android:exported="true"/></application>'),
             "AndroidManifest"),
            ("classes.jar", zippe({**bon, "com/vorqalux/sdk/VorqaluxReceiver$Etranger.class": b""}), "Etranger"),
            ("classes.jar", zippe({**bon, "META-INF/sdk.kotlin_module": b""}), "sdk.kotlin_module"),
            ("classes.jar", zippe({n: c for n, c in bon.items() if "Config" not in n}), "manque .*Config"),
            ("classes.jar", zippe({**bon, RECEPTEUR: b"rien"}), "illisible"),
            ("classes.jar", zippe({**bon, RECEPTEUR: bon[RECEPTEUR].replace(b"\0\x3d", b"\0\x41")}), "Java 17"),
            ("classes.jar", zippe({**bon, RECEPTEUR: bon[RECEPTEUR].replace(b"Receiver", b"Autre")}), "autre classe"),
            ("classes.jar", zippe({**bon, m.MODULE_KOTLIN: b"x"}), "module Kotlin"),
        ):
            with self.subTest(nom=nom, motif=motif):
                f = aar()
                if valeur is None:
                    del f[nom]
                else:
                    f[nom] = valeur
                self.ecrire(f)
                self.refuse(motif)

    def test_chemins_de_poste(self):
        for chemin in (rb"C:\Users\utilisateur\a.rs", rb"C:\vorqalux_tmp\lots\a.rs", b"D:/dev/VORQALUX/a.rs",
                       b"/home/utilisateur/a.rs", b"/root/.cargo/registry/a.rs", b"/mnt/d/dev/VORQALUX/a.rs",
                       b"/Users/utilisateur/a.rs"):
            with self.subTest(chemin):
                self.assertTrue(m.CHEMIN.search(b"\0" + chemin))
        for admis in (b"/rustc/0123abcd/library/std/src/a.rs", b"cargo/registry/src/a.rs", b"https://vorqalux.com/a/b",
                      b"/mnt/disks/build-disk/src/googleplex-android/llvm-r1/a.cpp"):
            self.assertIsNone(m.CHEMIN.search(b"\0" + admis), admis)
        c = classes()
        c[RECEPTEUR] += b"/root/.cargo/registry/a.rs"
        self.ecrire({**aar(), "classes.jar": zippe(c)})
        self.refuse("chemin du poste")

    def test_sources_et_javadoc(self):
        self.ecrire(javadoc={"index.html": "<script/>"})
        self.refuse("jar de javadoc")
        self.sources.popitem()
        self.ecrire()
        self.refuse("jar de sources différent")

    def test_archive(self):
        def archive(controle=lambda f, asc: "ABCD", cle=None):
            m.archive(self.lot, self.sortie, cle, controle)

        def refuse(motif, **options):
            with self.assertRaisesRegex(m.Refus, motif):
                archive(**options)
            self.assertFalse(self.sortie.exists())

        refuse("aucun essai")
        with mock.patch.object(m, "construire"):
            m.essai(self.lot)
        refuse("non signé")
        self.signer()
        # Contenu changé depuis l'essai, d'un seul octet valide : l'essai ne vaut plus.
        self.ecrire(texte_pom=pom() + "\n")
        refuse("autre lot")
        with mock.patch.object(m, "construire", side_effect=m.Refus("la construction échoue")):
            with self.assertRaises(m.Refus):
                m.essai(self.lot)
        refuse("aucun essai")
        with mock.patch.object(m, "construire"):
            m.essai(self.lot)

        def refuser(f, asc):
            raise m.Refus("signature refusée")

        refuse("refusée", controle=refuser)
        refuse("plusieurs clés", controle=lambda f, asc: asc.name)
        refuse("clé attendue", cle="1234")
        (self.lot / m.BASE / "maven-metadata.xml").write_text("<metadata/>")
        archive(cle="ab cd")
        with zipfile.ZipFile(self.sortie) as z:
            noms = z.namelist()
        self.assertEqual(len(noms), 5 * (1 + 1 + len(m.SOMMES)))
        prefixe = f"com/vorqalux/vorqalux-sdk/{V}/{B}"
        self.assertTrue(all(n.startswith(prefixe) for n in noms), noms)
        with self.assertRaisesRegex(m.Refus, "existe déjà"):
            archive()

    def test_journal_de_l_appareil(self):
        empreinte = "0123456789ab" + "c" * 52

        def lignes(n, textes, pid=70, variante="r8", aar_lu=empreinte):
            return [f"12-30 12:00:00.000  {pid}  99 I VQ-SDK-ESSAI: [passage {n} ; {variante} ; aar {aar_lu[:12]} ; "
                    f"pid {pid}] {t}" for t in textes]

        entier = ["DEPART (complet) ; x", "OK 1/3 x", "VERDICT PASS (complet)"]
        tuer = ["DEPART (tuer) ; x", "PROCESSUS TUE : lancer la phase reprendre"]
        reprendre = ["DEPART (reprendre) ; x", "VERDICT PASS (reprendre)"]
        journal = self.sortie.with_name("journal.txt")

        def lire(*l):
            journal.write_text("\n".join(["--------- beginning of main", *l]), "utf-8")
            return m.verdict(journal, empreinte)

        bons = [*lignes(1, entier, 70, "debug"), *lignes(2, tuer, 71), *lignes(3, reprendre, 72)]
        self.assertEqual(len(lire(*bons)), 3)
        for motif, l in {
            "aucun passage": [],
            "2 DEPART": lignes(1, [entier[0], *entier]),
            "plusieurs PID": lignes(1, entier[:2]) + lignes(1, entier[2:], pid=71),
            "fin \\[\\]": lignes(1, entier[:2]),
            "VERDICT ECHEC": lignes(1, [entier[0], "VERDICT ECHEC (complet) : x"]),
            "en dernier": lignes(1, [*entier, "VERDICT PASS (complet)"]),
            "AAR": lignes(1, entier, aar_lu="f" * 64),
            "verdict sans passage": bons + ["12-30 12:00 I VQ-SDK-ESSAI: VERDICT PASS (complet)"],
        }.items():
            with self.subTest(motif), self.assertRaisesRegex(m.Refus, motif):
                lire(*l)

    @unittest.skipUnless(m.shutil.which("gpg"), "gpg absent")
    def test_signatures_par_gpg(self):
        """Clés jetables, dans un trousseau temporaire : seule une clé principale en cours de validité passe."""
        t = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.addCleanup(t.cleanup)
        env = mock.patch.dict(os.environ, {"GNUPGHOME": posix(t.name)})
        env.start()
        self.addCleanup(env.stop)

        def gpg(*args):
            r = subprocess.run(["gpg", "--batch", "--yes", "--pinentry-mode", "loopback", "--passphrase", "", *args],
                               capture_output=True, text=True, errors="replace")
            self.assertEqual(r.returncode, 0, r.stderr)
            return r.stdout

        self.addCleanup(subprocess.run, ["gpgconf", "--kill", "all"], capture_output=True)
        fichier = Path(t.name) / "f"
        fichier.write_text("contenu")

        def signature(nom, *options):
            asc = Path(t.name) / f"{nom}.asc"
            gpg(*options, "-u", f"{nom}@exemple", "--armor", "--detach-sign", "-o", posix(asc), posix(fichier))
            return asc

        gpg("--quick-generate-key", "principale@exemple", "ed25519", "sign", "never")
        bonne = signature("principale")
        self.assertRegex(m.signature_valable(fichier, bonne), "^[0-9A-F]{40}$")
        fichier.write_text("altéré")
        with self.assertRaisesRegex(m.Refus, "refusée par gpg"):
            m.signature_valable(fichier, bonne)
        fichier.write_text("contenu")
        gpg("--quick-generate-key", "avec-sous-cle@exemple", "ed25519", "sign", "never")
        cle = [x.split(":")[9] for x in gpg("--with-colons", "-k", "avec-sous-cle@exemple").splitlines()
               if x.startswith("fpr:")][0]
        gpg("--quick-add-key", cle, "ed25519", "sign", "never")
        with self.assertRaisesRegex(m.Refus, "sous-clé"):
            m.signature_valable(fichier, signature("avec-sous-cle"))
        gpg("--faked-system-time", "20200101T000000", "--quick-generate-key", "expiree@exemple", "ed25519", "sign", "1d")
        with self.assertRaisesRegex(m.Refus, "EXPKEYSIG"):
            m.signature_valable(fichier, signature("expiree", "--faked-system-time", "20200101T010000"))


class Depot(unittest.TestCase):
    """Le dépôt lui-même, sans Gradle ni cargo : ce que `:sdk:checkReleaseAarContent` refuserait plus tard."""

    def test_avis_du_cargo_lock_courant(self):
        """Les avis joints à l'AAR citent l'empreinte du Cargo.lock : un Cargo.lock changé sans relancer
        tools/third_party_notices.py rend le lot infabricable (vu le 2026-12-30, après la fusion de deux lots)."""
        racine = Path(__file__).resolve().parent.parent
        ligne = f"Cargo.lock (SHA-256) : {hashlib.sha256((racine / 'Cargo.lock').read_bytes()).hexdigest()}"
        avis = sorted((racine / "apps/android/sdk/licenses").glob("THIRD_PARTY_NOTICES_*.txt"))
        self.assertEqual([a.name for a in avis],
                         ["THIRD_PARTY_NOTICES_vorqalux_rx.txt", "THIRD_PARTY_NOTICES_vorqalux_tx.txt"])
        for a in avis:
            with self.subTest(a.name):
                self.assertIn(ligne, a.read_text(encoding="utf-8").splitlines(),
                              "avis d'un autre Cargo.lock : relancer tools/third_party_notices.py")


def posix(chemin):
    """Chemin pour gpg : celui de Git Bash veut /c/… sous Windows."""
    c = Path(chemin).as_posix()
    return f"/{c[0].lower()}{c[2:]}" if os.name == "nt" and c[1:2] == ":" else c


if __name__ == "__main__":
    unittest.main()
