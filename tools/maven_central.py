#!/usr/bin/env python3
"""Lot Maven Central du SDK Kotlin (com.vorqalux:vorqalux-sdk) : contrôle, essai, archive du portail.

Le lot est le dépôt Maven local que fabrique `./gradlew --offline :sdk:lotMavenCentral` dans
apps/android/sdk/build/maven-central. Ce script ne signe rien, n'envoie rien, n'a pas de réseau.

  python tools/maven_central.py verifier [LOT]
      arbre git propre et commit du POM (scm/tag) égal à HEAD ; fichiers attendus et eux seuls, sommes de
      contrôle ; POM, métadonnées Gradle, manifeste et propriétés de l'AAR comparés EN ENTIER à la forme
      attendue, écrite ici : un élément de plus est un refus ; bibliothèques du relevé d'empreintes, licence, avis
      et règles R8 du dépôt, classes de apps/android/sdk/api/classes.txt ; sources ; aucun chemin de poste.
  python tools/maven_central.py essai [LOT]
      projet Android neuf, dans un dossier temporaire hors du dépôt, qui dépend de l'artefact et compile
      hors ligne les exemples de docs/sdk en APK, réduit par R8 et non réduit, avec le plus petit compileSdk
      que l'AAR annonce (COMPILE_SDK_MIN). Il compile : rien n'est
      lancé sur un appareil. Exige JAVA_HOME et ANDROID_HOME (source tools/env.sh).
  python tools/maven_central.py appareil DOSSIER [LOT]
      APK d'essai à lancer sur un appareil ou un émulateur (arm64-v8a, x86_64), écrits dans DOSSIER :
      essai-sdk.apk, et essai-sdk-r8.apk, réduit par R8. Même dépendance à l'artefact du lot ; sources dans
      apps/android/sdk/essai-appareil. Aucune autorisation, clé de débogage, jamais publiés. Rien n'est
      installé ni lancé ici ; verdict dans logcat, étiquette VQ-SDK-ESSAI.
  python tools/maven_central.py verdict JOURNAL
      relit un journal de cet essai (adb logcat -s VQ-SDK-ESSAI > JOURNAL) : par passage, un seul DEPART, un
      seul VERDICT, un seul PID, et l'AAR du lot présent. Échoue sinon, ou sans aucun passage.
  python tools/maven_central.py archive SORTIE.zip [LOT] [--cle EMPREINTE]
      verifier, plus : un `essai` réussi sur ces mêmes fichiers (relevé à côté du lot) ; dépôt public (origin)
      et commit contenu dans origin/main, comme pour les crates ; puis
      une signature NOM.asc valable, par une clé principale non expirée, à côté de chacun des cinq fichiers ;
      puis
      l'archive à déposer dans le portail. Affiche l'empreinte de la clé qui a signé ; --cle exige celle-là.
      Refuse d'écraser SORTIE.zip.

Signatures : la personne qui tient la clé écrit, dans LOT/com/vorqalux/vorqalux-sdk/VERSION/, un
fichier `.asc` détaché par fichier que liste `verifier` (`gpg --armor --detach-sign FICHIER`), sans
toucher aux fichiers. Refaire le lot efface les signatures. Le portail vérifie avec la clé PRINCIPALE, qui ne
doit pas avoir de sous-clé de signature, et lit la clé publique sur un serveur de clés : l'y déposer d'abord
(`gpg --keyserver keyserver.ubuntu.com --send-keys CLÉ`). Ce dépôt n'est pas vérifié ici (pas de réseau).

Exigences, lues le 2026-12-30 :
  https://central.sonatype.org/publish/requirements/         sources et javadoc (un jar sans contenu est
      admis), .md5 et .sha1 de chaque fichier (.sha256 et .sha512 facultatifs), .asc de chaque fichier
      (ni somme pour un .asc, ni signature pour une somme), POM avec coordonnées, packaging, name,
      description, url, licenses, developers, scm ; version sans -SNAPSHOT.
  https://central.sonatype.org/publish/requirements/gpg/     clé principale, serveurs de clés admis
  https://central.sonatype.org/publish/publish-portal-upload/  archive zip ou tar.gz, dossiers du dépôt
      Maven, 1 Go au plus.
maven-metadata.xml, que Gradle écrit pour un dépôt local, n'y est pas demandé : laissé hors de l'archive.

Code de retour : 0 si tout passe, 1 sinon, 2 si la commande est mal écrite.
"""

import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile
from io import BytesIO
from pathlib import Path

DEPOT = Path(__file__).resolve().parent.parent
SDK = DEPOT / "apps/android/sdk"
LOT = SDK / "build/maven-central"
GROUPE, ARTEFACT = "com.vorqalux", "vorqalux-sdk"
BASE = Path(*GROUPE.split("."), ARTEFACT)
SOMMES = ("md5", "sha1", "sha256", "sha512")
TAILLE_MAX = 10**9
NS = "{http://maven.apache.org/POM/4.0.0}"
XSI = "{http://www.w3.org/2001/XMLSchema-instance}"
MACHINES = {"arm64-v8a": 183, "x86_64": 62}  # e_machine : EM_AARCH64, EM_X86_64
LICENCES = ("LICENSE.txt", "NOTICE.txt", "THIRD_PARTY_NOTICES_vorqalux_rx.txt",
            "THIRD_PARTY_NOTICES_vorqalux_tx.txt", "COPYRIGHT-library.html")
AAR = {"AndroidManifest.xml", "R.txt", "classes.jar", "proguard.txt",
       "META-INF/com/android/build/gradle/aar-metadata.properties",
       *(f"licenses/{n}" for n in LICENCES),
       *(f"jni/{abi}/libvorqalux_{s}.so" for abi in MACHINES for s in ("rx", "tx"))}
# Sa version borne le compilateur de qui l'emploie (apps/android/sdk/build.gradle.kts).
STDLIB = "2.2.10"
DESCRIPTION = ("Experimental Android library that sends and receives files through the light of a screen and a "
               "camera, without any network. Kotlin API, native libraries for arm64-v8a and x86_64.")
DEPOT_SCM = "scm:git:https://github.com/freeKC/VORQALUX.git"
# Éléments du POM qui portent un texte, dans l'ordre, chemin et valeur ; rien d'autre n'est admis.
POM = [
    ("modelVersion", "4.0.0"), ("groupId", GROUPE), ("artifactId", ARTEFACT), ("version", "{version}"),
    ("packaging", "aar"), ("name", "VORQALUX SDK for Android"), ("description", DESCRIPTION),
    ("url", "https://vorqalux.com"), ("licenses/license/name", "Apache-2.0"),
    ("licenses/license/url", "https://www.apache.org/licenses/LICENSE-2.0.txt"),
    ("licenses/license/distribution", "repo"), ("developers/developer/id", "freeKC"),
    ("developers/developer/name", "APROGSYS"), ("developers/developer/organization", "APROGSYS"),
    ("developers/developer/organizationUrl", "https://vorqalux.com"), ("scm/connection", DEPOT_SCM),
    ("scm/developerConnection", DEPOT_SCM), ("scm/tag", "{commit}"),
    ("scm/url", "https://github.com/freeKC/VORQALUX"),
    ("dependencies/dependency/groupId", "org.jetbrains.kotlin"),
    ("dependencies/dependency/artifactId", "kotlin-stdlib"), ("dependencies/dependency/version", STDLIB),
    ("dependencies/dependency/scope", "compile"),
]
# Chemin absolu d'un poste ou d'une machine de construction. Les chemins /rustc/<empreinte>/ de la
# bibliothèque standard, les mêmes partout, n'en sont pas ; ni celui de la machine de Google qui a construit le
# NDK, que porte libunwind.
CHEMIN = re.compile(
    rb"(?i)(?<![\w])[a-z]:(?:\\[\w .-]{2,}\\|/(?:users|dev|program files|vorqalux_tmp)/)"
    rb"|/(?!mnt/disks/build-disk/src/googleplex-android/)(?:home|root|users|mnt|media|private|opt|workspace|builds)/[\w.-]+/")
# Plus petit compileSdk admis chez l'application (aarMetadata de apps/android/sdk/build.gradle.kts), et le
# minSdk du module. `essai` construit avec le premier.
COMPILE_SDK_MIN, SDK_MIN = 34, 26
MANIFESTE_AAR = f'''<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="com.vorqalux.sdk" >

    <uses-sdk android:minSdkVersion="{SDK_MIN}" />

</manifest>'''
PROPRIETES_AAR = f'''aarFormatVersion=1.0
aarMetadataVersion=1.0
minCompileSdk={COMPILE_SDK_MIN}
minCompileSdkExtension=0
minAndroidGradlePluginVersion=1.0.0
coreLibraryDesugaringEnabled=false'''
MODULE_KOTLIN = "META-INF/com.vorqalux.sdk.kotlin_module"
JAVA_17 = 61  # version majeure des classes
DEPOT_PUBLIC = re.compile(r"(https://github\.com/|git@github\.com:)freeKC/VORQALUX(\.git)?/?")


class Refus(Exception):
    """Contrôle en échec."""


def exiger(vrai, message):
    if not vrai:
        raise Refus(message)


def entrees(octets, quoi):
    """Fichiers d'une archive zip, par nom ; refuse un doublon, un chemin absolu ou qui remonte."""
    with zipfile.ZipFile(BytesIO(octets)) as z:
        noms = [i.filename for i in z.infolist() if not i.is_dir()]
        exiger(len(noms) == len(set(noms)), f"{quoi} : entrée en double")
        for n in noms:
            exiger(not n.startswith("/") and ".." not in n.split("/") and "\\" not in n,
                   f"{quoi} : chemin {n}")
        return {n: z.read(n) for n in noms}


def git(*args):
    r = subprocess.run(["git", "-C", str(DEPOT), *args], capture_output=True)
    exiger(r.returncode == 0, f"git {args[0]} : {r.stderr.decode('utf-8', 'replace').strip()}")
    return r.stdout.decode("utf-8").strip()


def revision():
    """Commit du dépôt ; refuse un arbre modifié, fichier non suivi compris."""
    modifies = git("status", "--porcelain")
    exiger(not modifies, f"arbre git modifié, le lot ne correspondrait à aucun commit :\n{modifies}")
    return git("rev-parse", "HEAD")


def exiger_depot_public(commit):
    """Même règle que tools/publish-crates.sh : un commit privé ne se retrouverait nulle part."""
    exiger(DEPOT_PUBLIC.fullmatch(git("remote", "get-url", "origin")),
           "origin n'est pas le dépôt public : fabriquer le lot à publier depuis un clone de celui-ci")
    git("merge-base", "--is-ancestor", commit, "origin/main")


def references():
    """Empreintes attendues dans l'AAR : bibliothèques et notices de Rust du relevé, textes du dépôt."""
    natif = DEPOT / "crates/capi/jniLibs/empreintes.txt"
    exiger(natif.is_file(), f"{natif} absent : lancer tools/build-android-sdk-libs.sh")
    attendu = {}
    for ligne in natif.read_text(encoding="utf-8").splitlines():
        genre, _, reste = ligne.partition(" ")
        empreinte, _, nom = reste.partition(" ")
        if genre == "biblio":
            attendu[f"jni/{nom}"] = empreinte
        elif genre == "avis":
            attendu[f"licenses/{nom}"] = empreinte
    avis = "apps/android/sdk/licenses/THIRD_PARTY_NOTICES_vorqalux_{}.txt"
    for nom, source in {
        "licenses/LICENSE.txt": "apps/desktop/installer/LICENSE.txt",
        "licenses/NOTICE.txt": "apps/desktop/installer/NOTICE.txt",
        "licenses/THIRD_PARTY_NOTICES_vorqalux_rx.txt": avis.format("rx"),
        "licenses/THIRD_PARTY_NOTICES_vorqalux_tx.txt": avis.format("tx"),
        "proguard.txt": "apps/android/sdk/consumer-rules.pro",
    }.items():
        attendu[nom] = hashlib.sha256((DEPOT / source).read_bytes()).hexdigest()
    return attendu


def version_du_lot(lot):
    d = lot / BASE
    exiger(d.is_dir(), f"{d} absent : lancer ./gradlew --offline :sdk:lotMavenCentral")
    versions = [p.name for p in d.iterdir() if p.is_dir()]
    exiger(len(versions) == 1, f"une seule version attendue dans {d}, vu {versions}")
    v = versions[0]
    exiger(re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?", v) and not v.endswith("-SNAPSHOT"),
           f"version {v}")
    return v


def noms_a_signer(version):
    b = f"{ARTEFACT}-{version}"
    return [f"{b}.aar", f"{b}.pom", f"{b}.module", f"{b}-sources.jar", f"{b}-javadoc.jar"]


def verifier_arbre(lot, version):
    """Fichiers attendus et eux seuls, sommes exactes. Rend les octets des fichiers à signer."""
    dossier = BASE / version
    signer = noms_a_signer(version)
    attendus = {(dossier / n).as_posix() for n in signer}
    attendus |= {f"{a}.{s}" for a in attendus for s in SOMMES}
    vus = {p.relative_to(lot).as_posix() for p in lot.rglob("*") if p.is_file()}
    # Écrits par Gradle pour un dépôt local, ou posés pour l'archive : admis, contrôlés ailleurs.
    admis = {(BASE / "maven-metadata.xml").as_posix() + s for s in ("", *(f".{x}" for x in SOMMES))}
    admis |= {(dossier / f"{n}.asc").as_posix() for n in signer}
    exiger(not attendus - vus, f"fichiers absents : {sorted(attendus - vus)}")
    exiger(not vus - attendus - admis, f"fichiers étrangers : {sorted(vus - attendus - admis)}")
    contenu = {}
    for n in signer:
        octets = (lot / dossier / n).read_bytes()
        for s in SOMMES:
            lu = (lot / dossier / f"{n}.{s}").read_text(encoding="ascii").strip()
            exiger(lu == hashlib.new(s, octets).hexdigest(), f"{n}.{s} : somme fausse")
        contenu[n] = octets
    return contenu


def feuilles_xml(element, chemin=""):
    """Textes d'un document, dans l'ordre : (chemin sans espace de noms, texte) ; attributs compris."""
    vues = []
    for e in element:
        c = f"{chemin}/{e.tag.removeprefix(NS)}".lstrip("/")
        vues += [(f"{c}@{k}", v) for k, v in e.attrib.items()]
        vues += feuilles_xml(e, c) if len(e) else [(c, (e.text or "").strip())]
    return vues


def comparer(quoi, vu, voulu):
    """Refus qui dit ce qui manque et ce qui est en trop, entre deux listes."""
    if vu != voulu:
        en_trop = [x for x in vu if x not in voulu]
        manque = [x for x in voulu if x not in vu]
        raise Refus(f"{quoi} : en trop {en_trop}, manque {manque}" + ("" if en_trop or manque else ", ordre changé"))


def verifier_pom(octets, version, commit):
    racine = ET.fromstring(octets)
    exiger(racine.tag == f"{NS}project" and set(racine.attrib) <= {f"{XSI}schemaLocation"}, "POM : racine")
    valeurs = {"{version}": version, "{commit}": commit}
    comparer("POM", feuilles_xml(racine), [(c, valeurs.get(v, v)) for c, v in POM])
    # Dit à Gradle de lire le .module, qui porte le reste.
    exiger(b"<!-- do_not_remove: published-with-gradle-metadata -->" in octets, "POM : marqueur Gradle absent")


def module_attendu(version, contenu):
    """Métadonnées Gradle entières ; `createdBy` (version de Gradle) mis à part."""
    def fichier(nom):
        o = contenu[nom]
        return {"name": nom, "url": nom, "size": len(o), **{s: hashlib.new(s, o).hexdigest() for s in SOMMES}}

    def variante(nom, usage, fichiers, **attributs):
        return {"name": f"releaseVariantRelease{nom}Publication",
                "attributes": {"org.gradle.dependency.bundling": "external", "org.gradle.usage": usage, **attributs},
                "files": [fichier(f) for f in fichiers]}

    def bibliotheque(nom, usage):
        v = variante(nom, usage, [f"{ARTEFACT}-{version}.aar"],
                     **{"org.gradle.category": "library", "org.gradle.libraryelements": "aar"})
        v["dependencies"] = [{"group": "org.jetbrains.kotlin", "module": "kotlin-stdlib",
                              "version": {"requires": STDLIB}}]
        return v

    return {
        "formatVersion": "1.1",
        "component": {"group": GROUPE, "module": ARTEFACT, "version": version,
                      "attributes": {"org.gradle.status": "release"}},
        "variants": [bibliotheque("Api", "java-api"), bibliotheque("Runtime", "java-runtime"),
                     variante("Source", "java-runtime", [f"{ARTEFACT}-{version}-sources.jar"],
                              **{"org.gradle.category": "documentation", "org.gradle.docstype": "sources"})],
    }


def aplatir(x, chemin=""):
    """Valeurs d'un JSON, triées : (chemin, valeur)."""
    if isinstance(x, dict) and x:
        return sorted(y for k, v in x.items() for y in aplatir(v, f"{chemin}/{k}"))
    if isinstance(x, list) and x:
        return sorted(y for k, v in enumerate(x) for y in aplatir(v, f"{chemin}[{k}]"))
    return [(chemin, repr(x))]


def verifier_module(octets, version, contenu):
    m = json.loads(octets)
    par = m.pop("createdBy", None)
    exiger(isinstance(par, dict) and set(par) == {"gradle"} and set(par["gradle"]) == {"version"},
           f"métadonnées Gradle : createdBy {par}")
    comparer("métadonnées Gradle", aplatir(m), aplatir(module_attendu(version, contenu)))


def classes_figees():
    """Classes du jar, relevées par l'essai PublicApiTest du module."""
    return (SDK / "api/classes.txt").read_text(encoding="utf-8").split()


def verifier_aar(octets):
    f = entrees(octets, "AAR")
    exiger(set(f) == AAR, f"AAR : manquent {sorted(AAR - set(f))}, en trop {sorted(set(f) - AAR)}")
    for abi, machine in MACHINES.items():
        for s in ("rx", "tx"):
            so = f[f"jni/{abi}/libvorqalux_{s}.so"]
            exiger(so[:5] == b"\x7fELF\x02" and struct.unpack_from("<H", so, 18)[0] == machine,
                   f"AAR : libvorqalux_{s}.so n'est pas une bibliothèque {abi}")
    for nom, empreinte in references().items():
        exiger(hashlib.sha256(f[nom]).hexdigest() == empreinte, f"AAR : {nom} différent de l'original")
    exiger(f["AndroidManifest.xml"].decode("utf-8").replace("\r\n", "\n").strip() == MANIFESTE_AAR,
           "AAR : AndroidManifest.xml différent de la forme attendue")
    proprietes = f["META-INF/com/android/build/gradle/aar-metadata.properties"].decode("utf-8")
    comparer("AAR : aar-metadata.properties", sorted(proprietes.split()), sorted(PROPRIETES_AAR.split()))
    exiger(not f["R.txt"].strip(), "AAR : R.txt non vide, le module n'a pas de ressource")
    verrou = hashlib.sha256((DEPOT / "Cargo.lock").read_bytes()).hexdigest()
    for s in ("rx", "tx"):
        avis = f[f"licenses/THIRD_PARTY_NOTICES_vorqalux_{s}.txt"].decode("utf-8").splitlines()
        exiger(f"Cargo.lock (SHA-256) : {verrou}" in avis, f"AAR : avis de {s} d'un autre Cargo.lock")
        std = hashlib.sha256(f["licenses/COPYRIGHT-library.html"]).hexdigest()
        exiger(any(std in x for x in avis), f"AAR : avis de {s} d'une autre chaîne Rust")
        exiger(any("libunwind (LLVM" in x for x in avis), f"AAR : avis de {s} sans libunwind")
    classes = entrees(f["classes.jar"], "classes.jar")
    comparer("classes.jar", sorted(n for n in classes if n != "META-INF/MANIFEST.MF"),
             sorted([*classes_figees(), MODULE_KOTLIN]))
    for n, octets in classes.items():
        if n.endswith(".class"):
            exiger(octets[:4] == b"\xca\xfe\xba\xbe" and int.from_bytes(octets[6:8], "big") == JAVA_17,
                   f"classes.jar : {n} illisible, ou pas pour Java 17")
            exiger(n.removesuffix(".class").encode() in octets, f"classes.jar : {n} porte une autre classe")
    exiger(classes[MODULE_KOTLIN][:4] == b"\0\0\0\x03", "classes.jar : module Kotlin illisible")
    return f, classes


def verifier_jars(sources, javadoc):
    s = entrees(sources, "jar de sources")
    base = SDK / "src/main/java"
    voulus = {p.relative_to(base).as_posix(): p.read_bytes() for p in base.rglob("*.kt")}
    s.pop("META-INF/MANIFEST.MF", None)
    exiger(s == voulus, "jar de sources différent de apps/android/sdk/src/main/java")
    j = entrees(javadoc, "jar de javadoc")
    exiger(set(j) == {"META-INF/MANIFEST.MF", "README.txt"} and b"no generated API documentation" in j["README.txt"],
           "jar de javadoc : seul le renvoi minimal est attendu")
    return {**s, **j}


def verifier(lot):
    commit = revision()
    version = version_du_lot(lot)
    contenu = verifier_arbre(lot, version)
    b = f"{ARTEFACT}-{version}"
    verifier_pom(contenu[f"{b}.pom"], version, commit)
    verifier_module(contenu[f"{b}.module"], version, contenu)
    aar, classes = verifier_aar(contenu[f"{b}.aar"])
    jars = verifier_jars(contenu[f"{b}-sources.jar"], contenu[f"{b}-javadoc.jar"])
    for n, octets in {**aar, **classes, **jars, "POM": contenu[f"{b}.pom"]}.items():
        m = CHEMIN.search(octets) if n != "classes.jar" else None
        exiger(not m, f"{n} : chemin du poste {m and octets[m.start():m.end() + 40]!r}")
    print(f"lot {GROUPE}:{ARTEFACT}:{version}, commit {commit} : tous les contrôles passent. Fichiers à signer :")
    for n in noms_a_signer(version):
        print(f"  {len(contenu[n]):>9}  {hashlib.sha256(contenu[n]).hexdigest()}  {n}")
    return version, contenu


def releve_essai(lot):
    """Relevé du dernier `essai` réussi : à côté du lot, dans le dossier de construction, jamais dedans."""
    return lot.with_name(lot.name + "-essai.json")


def empreintes_du_lot(version, contenu):
    return {"version": version, "compileSdk": COMPILE_SDK_MIN,
            **{n: hashlib.sha256(o).hexdigest() for n, o in sorted(contenu.items())}}


def exiger_essai(lot, version, contenu):
    r = releve_essai(lot)
    exiger(r.is_file(), "aucun essai réussi de ce lot : lancer d'abord `essai`")
    exiger(json.loads(r.read_text(encoding="utf-8")) == empreintes_du_lot(version, contenu),
           "le dernier essai réussi portait sur un autre lot : relancer `essai`")


def signature_valable(fichier, asc):
    """Refuse une signature que gpg ne reconnaît pas (clé publique dans le trousseau de l'appelant), d'une clé
    expirée ou révoquée, ou d'une sous-clé : le portail ne vérifie qu'avec la clé principale. Rend son empreinte."""
    gpg = shutil.which("gpg")
    exiger(gpg, "gpg introuvable : signatures non vérifiables")
    r = subprocess.run([gpg, "--batch", "--status-fd", "1", "--verify", str(asc), str(fichier)],
                       capture_output=True)
    etats = {}
    for ligne in r.stdout.decode("utf-8", "replace").splitlines():
        if ligne.startswith("[GNUPG:] "):
            mots = ligne.split()
            etats[mots[1]] = mots[2:]
    # GOODSIG est remplacé par EXPKEYSIG ou REVKEYSIG pour une clé expirée ou révoquée.
    exiger(r.returncode == 0 and "GOODSIG" in etats and "VALIDSIG" in etats,
           f"{asc.name} : signature refusée par gpg ({', '.join(sorted(etats)) or 'aucun état'})")
    signataire, principale = etats["VALIDSIG"][0], etats["VALIDSIG"][-1]
    exiger(signataire == principale, f"{asc.name} : signée par une sous-clé de {principale}")
    return principale


def archive(lot, sortie, cle=None, controle=signature_valable):
    exiger(not sortie.exists(), f"{sortie} existe déjà")
    exiger(sortie.suffix == ".zip", "SORTIE.zip attendue")
    version, contenu = verifier(lot)
    exiger_essai(lot, version, contenu)
    exiger_depot_public(revision())
    dossier = BASE / version
    fichiers, cles = {}, set()
    for n in noms_a_signer(version):
        asc = lot / dossier / f"{n}.asc"
        exiger(asc.is_file(), f"{asc.name} absente : lot non signé")
        cles.add(controle(lot / dossier / n, asc))
        fichiers[n] = contenu[n]
        fichiers[asc.name] = asc.read_bytes()
        for s in SOMMES:
            fichiers[f"{n}.{s}"] = (lot / dossier / f"{n}.{s}").read_bytes()
    exiger(len(cles) == 1, f"plusieurs clés de signature : {sorted(cles)}")
    signataire = cles.pop()
    exiger(cle is None or signataire.upper() == cle.replace(" ", "").upper(),
           f"signé par {signataire}, clé attendue {cle}")
    exiger(sum(map(len, fichiers.values())) < TAILLE_MAX, "archive au-delà de 1 Go")
    with zipfile.ZipFile(sortie, "x", zipfile.ZIP_DEFLATED) as z:
        for n in sorted(fichiers):
            z.writestr(zipfile.ZipInfo((dossier / n).as_posix(), (1980, 2, 1, 0, 0, 0)), fichiers[n],
                       zipfile.ZIP_DEFLATED)
    print(f"archive : {sortie} ({sortie.stat().st_size} octets, {len(fichiers)} fichiers)")
    print(f"signé par la clé {signataire}"
          + ("" if cle else " : à comparer à la clé du projet (--cle EMPREINTE l'exige)"))


# ---------------------------------------------------------------------------- projet neuf

REGLAGES = '''pluginManagement {{ repositories {{ google(); mavenCentral() }} }}
dependencyResolutionManagement {{
    repositories {{
        exclusiveContent {{
            forRepository {{ maven {{ url = uri("{lot}") }} }}
            filter {{ includeGroup("com.vorqalux") }}
        }}
        google()
        mavenCentral()
    }}
}}
rootProject.name = "essai-vorqalux-sdk"
'''
# Le second greffon n'est là que pour la version de Kotlin, celle du dépôt : la seule en cache hors ligne.
CONSTRUCTION = '''plugins {{
    id("com.android.application") version "{agp}"
    id("org.jetbrains.kotlin.plugin.compose") version "{kotlin}" apply false
}}
android {{
    namespace = "{paquet}"
    compileSdk = {sdk}
    defaultConfig {{ applicationId = "{paquet}"; minSdk = 26; targetSdk = {sdk} }}
    buildTypes {{
        release {{
            isMinifyEnabled = true
            {signature}
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }}
    }}
}}
dependencies {{ implementation("com.vorqalux:vorqalux-sdk:{version}") }}
'''
MANIFESTE = '''<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application>
        <activity android:name=".Principale" android:exported="true" />
    </application>
</manifest>
'''
# Une activité qui atteint les exemples : R8 garde ce qu'ils emploient, et rien que cela.
ACTIVITE = '''
class Principale : android.app.Activity() {
    override fun onCreate(state: android.os.Bundle?) {
        super.onCreate(state)
        val sending = intent.hasExtra("envoi")
        Thread {
            if (sending) {
                send(File(filesDir, "f"), VorqaluxSender.Surface(1280, 800, 60.0), { null }, { _, _ -> })
            } else {
                receive(File(filesDir, "m"), { null }, { true }, {}) { _, content -> println(describe(content)) }
                val again = VorqaluxReceiver.Config(1L shl 30).apply { askBeforeResume = true }
                VorqaluxReceiver.open(File(filesDir, "m"), again).close()
            }
        }.start()
    }
}
'''


def exemples():
    """Exemples de docs/sdk, régions ANCHOR de MinimalExamplesTest.kt, et leur classe CameraImage."""
    src = (SDK / "src/test/java/com/vorqalux/sdk/MinimalExamplesTest.kt").read_text(encoding="utf-8")
    morceaux = [re.search(rf"// ANCHOR: {a}\n(.*?)// ANCHOR_END: {a}\n", src, re.S)[1]
                for a in ("kotlin_send", "kotlin_receive", "kotlin_content")]
    image = re.search(r"^class CameraImage\(.*\)$", src, re.M)[0]
    tete = ("package example.essai\n\nimport com.vorqalux.sdk.DeliveredContent\n"
            "import com.vorqalux.sdk.VorqaluxReceiver\nimport com.vorqalux.sdk.VorqaluxSender\n"
            "import java.io.File\nimport java.nio.ByteBuffer\n\n")
    return tete + image + "\n\n" + "\n".join(morceaux) + ACTIVITE


def verifier_apk(apk, aar):
    with zipfile.ZipFile(apk) as z:
        noms = z.namelist()
        for abi in MACHINES:
            for s in ("rx", "tx"):
                n = f"{abi}/libvorqalux_{s}.so"
                exiger(f"lib/{n}" in noms, f"{apk.name} : lib/{n} absente")
                # AGP peut réduire la bibliothèque : l'AAR l'est déjà, elle ne doit pas changer.
                exiger(z.read(f"lib/{n}") == aar[f"jni/{n}"], f"{apk.name} : lib/{n} modifiée")
        dex = b"".join(z.read(n) for n in noms if n.endswith(".dex"))
        # Noms liés au natif par leur nom : R8 ne doit ni les retirer ni les changer.
        for mot in (b"Lcom/vorqalux/sdk/internal/RxNative;", b"Lcom/vorqalux/sdk/internal/TxNative;",
                    b"nativeOpen", b"nativeSubmitFrame", b"nativeStage"):
            exiger(mot in dex, f"{apk.name} : {mot.decode()} absent du code")
        exiger(not any("THIRD_PARTY" in n or "COPYRIGHT-library" in n for n in noms),
               f"{apk.name} : avis versés dans l'APK")


def construire(lot, paquet, sources, manifeste, sdk, signature=""):
    """Projet neuf hors du dépôt, construit hors ligne ; rend les octets des APK, par variante."""
    version, contenu = verifier(lot)
    aar = entrees(contenu[f"{ARTEFACT}-{version}.aar"], "AAR")
    catalogue = (DEPOT / "apps/android/gradle/libs.versions.toml").read_text(encoding="utf-8")
    agp, kotlin = (re.search(rf'^{k} = "([^"]+)"', catalogue, re.M)[1] for k in ("agp", "kotlin"))
    with tempfile.TemporaryDirectory(prefix="vq-maven-essai-") as tmp:
        p = Path(tmp).resolve()
        exiger(DEPOT not in p.parents, "dossier temporaire dans le dépôt")
        for n in ("gradlew", "gradlew.bat", "gradle/wrapper/gradle-wrapper.jar",
                  "gradle/wrapper/gradle-wrapper.properties"):
            (p / n).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(DEPOT / "apps/android" / n, p / n)
        code = p / "src/main/java" / Path(*paquet.split("."))
        code.mkdir(parents=True)
        for nom, texte in {
            **{code / n: t for n, t in sources.items()},
            p / "src/main/AndroidManifest.xml": manifeste,
            p / "settings.gradle.kts": REGLAGES.format(lot=lot.resolve().as_uri()),
            p / "build.gradle.kts": CONSTRUCTION.format(
                agp=agp, kotlin=kotlin, version=version, paquet=paquet, sdk=sdk,
                signature=signature),
            p / "gradle.properties": "org.gradle.jvmargs=-Xmx2g\nandroid.useAndroidX=true\n",
        }.items():
            nom.write_text(texte, encoding="utf-8")
        commande = [str(p / "gradlew.bat")] if os.name == "nt" else ["sh", str(p / "gradlew")]
        r = subprocess.run([*commande, "--offline", "--no-daemon", "--max-workers=2", "assembleDebug",
                            "assembleRelease"], cwd=p, capture_output=True)
        sortie = (r.stdout + r.stderr).decode("utf-8", "replace")
        exiger(r.returncode == 0, "projet neuf : la construction échoue\n" + sortie[-4000:])
        rendus = {}
        for variante in ("debug", "release"):
            apks = list((p / "build/outputs/apk" / variante).glob("*.apk"))
            exiger(len(apks) == 1, f"projet neuf : APK {variante} {apks}")
            verifier_apk(apks[0], aar)
            rendus[variante] = apks[0].read_bytes()
            print(f"projet neuf : {apks[0].name} ({len(rendus[variante])} octets), bibliothèques et noms "
                  "natifs en place")
        return rendus


def essai(lot):
    releve_essai(lot).unlink(missing_ok=True)
    construire(lot, "example.essai", {"Principale.kt": exemples()}, MANIFESTE, COMPILE_SDK_MIN)
    version, contenu = verifier(lot)
    releve_essai(lot).write_text(json.dumps(empreintes_du_lot(version, contenu), indent=1) + "\n", encoding="utf-8")
    print(f"essai : tout passe avec compileSdk {COMPILE_SDK_MIN} (compilation seule, rien n'a tourné sur un appareil)")


def outil_android(nom):
    """Dernier outil `nom` des build-tools du SDK Android."""
    base = Path(os.environ.get("ANDROID_HOME", "")) / "build-tools"
    vus = [p for p in base.glob(f"*/{nom}*") if p.stem == nom]
    exiger(vus, f"{nom} introuvable dans {base} (ANDROID_HOME)")
    return str(max(vus, key=lambda p: [int(x) for x in re.findall(r"\d+", p.parent.name)]))


def lire(commande):
    r = subprocess.run(commande, capture_output=True)
    exiger(r.returncode == 0, f"{commande[1]} : {r.stderr.decode('utf-8', 'replace')[-500:]}")
    return r.stdout.decode("utf-8", "replace")


def empreinte_aar(lot):
    version = version_du_lot(lot)
    return hashlib.sha256((lot / BASE / version / f"{ARTEFACT}-{version}.aar").read_bytes()).hexdigest()


LIGNE = re.compile(r"\[passage (\d+) ; (debug|r8) ; aar ([0-9a-f]{12}) ; pid (\d+)\] (.*)")


def verdict(journal, aar):
    """Un passage par processus : un DEPART, puis un VERDICT PASS, ou PROCESSUS TUE en phase tuer. `aar` : empreinte
    attendue. Rend les passages lus."""
    passages, etrangers = {}, set()
    for ligne in journal.read_text(encoding="utf-8", errors="replace").splitlines():
        m = LIGNE.search(ligne)
        if m:
            passages.setdefault((m[1], m[2], m[3]), []).append((m[4], m[5].strip()))
        elif "VQ-SDK-ESSAI" in ligne and "VERDICT" in ligne:
            etrangers.add(ligne.strip())
    exiger(passages, f"{journal} : aucun passage")
    exiger(not etrangers, f"{journal} : verdict sans passage {sorted(etrangers)}")
    for (n, variante, empreinte), lignes in passages.items():
        quoi = f"passage {n} ({variante})"
        exiger(aar.startswith(empreinte), f"{quoi} : AAR {empreinte}, lot {aar[:12]}")
        exiger(len({pid for pid, _ in lignes}) == 1, f"{quoi} : plusieurs PID")
        departs = [t for _, t in lignes if t.startswith("DEPART")]
        exiger(len(departs) == 1 and lignes[0][1] == departs[0],
               f"{quoi} : {len(departs)} DEPART, un seul attendu, en tête")
        phase = re.match(r"DEPART \((\w+)\)", departs[0])[1]
        fins = [t for _, t in lignes if t.startswith(("VERDICT", "PROCESSUS TUE"))]
        voulu = "PROCESSUS TUE" if phase == "tuer" else f"VERDICT PASS ({phase})"
        exiger(len(fins) == 1 and fins[0].startswith(voulu) and lignes[-1][1] == fins[0],
               f"{quoi}, phase {phase} : fin {fins}, attendu « {voulu} » une fois, en dernier")
        print(f"{quoi}, phase {phase}, pid {lignes[0][0]} : {fins[0]}")
    return passages


def appareil(lot, dossier):
    base = SDK / "essai-appareil"
    controle = SDK / "src/test/java/com/vorqalux/sdk/essai/DeviceCheck.kt"
    sources = {f.name: f.read_text(encoding="utf-8") for f in (base / "Principale.kt", controle)}
    sources["Identite.kt"] = f'package com.vorqalux.sdk.essai\n\nconst val AAR_SHA256 = "{empreinte_aar(lot)}"\n'
    rendus = construire(lot, "com.vorqalux.sdk.essai", sources,
                        (base / "AndroidManifest.xml").read_text(encoding="utf-8"), 36,
                        'signingConfig = signingConfigs.getByName("debug")')
    dossier.mkdir(parents=True, exist_ok=True)
    for variante, nom in (("debug", "essai-sdk.apk"), ("release", "essai-sdk-r8.apk")):
        apk = dossier / nom
        apk.write_bytes(rendus[variante])
        badge = lire([outil_android("aapt2"), "dump", "badging", str(apk)])
        exiger("package: name='com.vorqalux.sdk.essai'" in badge, f"{nom} : paquet")
        exiger("uses-permission" not in badge, f"{nom} : demande une autorisation")
        exiger("native-code: 'arm64-v8a' 'x86_64'" in badge, f"{nom} : architectures")
        lire([outil_android("zipalign"), "-c", "-P", "16", "4", str(apk)])
        lire([shutil.which("java") or "java", "-jar",
              str(Path(outil_android("aapt2")).parent / "lib/apksigner.jar"), "verify", str(apk)])
        print(f"{apk} : {len(rendus[variante])} octets, SHA-256 {hashlib.sha256(rendus[variante]).hexdigest()}")
    print("appareil : APK prêts (signés, aucune autorisation, deux architectures) ; rien n'a été lancé")


def main(args):
    cle = None
    if "--cle" in args:
        i = args.index("--cle")
        cle, args = (args[i + 1] if i + 1 < len(args) else ""), args[:i] + args[i + 2:]
    commande, reste = (args[0], args[1:]) if args else (None, [])
    sans_cle = cle is None
    try:
        if commande in ("verifier", "essai") and len(reste) <= 1 and sans_cle:
            {"verifier": verifier, "essai": essai}[commande](Path(reste[0]) if reste else LOT)
        elif commande == "archive" and 1 <= len(reste) <= 2 and cle != "":
            archive(Path(reste[1]) if len(reste) == 2 else LOT, Path(reste[0]), cle)
        elif commande == "appareil" and 1 <= len(reste) <= 2 and sans_cle:
            appareil(Path(reste[1]) if len(reste) == 2 else LOT, Path(reste[0]))
        elif commande == "verdict" and len(reste) == 1 and sans_cle:
            verdict(Path(reste[0]), empreinte_aar(LOT))
        else:
            print(__doc__, file=sys.stderr)
            return 2
    except (Refus, OSError, KeyError, ValueError, zipfile.BadZipFile, ET.ParseError) as e:
        print(f"ÉCHEC : {e.__class__.__name__ if not isinstance(e, Refus) else 'lot'} : {e}",
              file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stderr.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv[1:]))
