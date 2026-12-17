#!/usr/bin/env python3
"""Contrôle des liens du dépôt, sur les fichiers suivis par git (étape bloquante `check_links` de
`tools/ci.sh`). Un déplacement de fichiers ou de dossiers qui casse un lien se voit ici.

1. Liens relatifs des `.md` : `[t](chemin)`, `[t](chemin#ancre)`, `[t](#ancre)`, images
   `![t](chemin)`, définitions de référence `[id]: chemin`, attributs `href` et `src` des
   éléments HTML écrits dans la page. La cible doit être suivie par git (fichier, ou dossier qui
   contient au moins un fichier suivi) ; quand elle est un `.md`, l'ancre doit être l'un de ses
   titres, converti à la manière de GitHub (minuscules, ponctuation retirée, espaces en tirets,
   suffixe -1, -2 pour les doublons), ou un `id`/`name` HTML de la page. Les blocs de code, le
   code en ligne et les commentaires HTML sont ignorés ; un lien qui porte un schéma (`https:`,
   `mailto:`) relève du point 2 ou n'est pas vérifié.
2. Liens `https://github.com/freeKC/VORQALUX/(blob|tree)/main/<chemin>` et
   `https://raw.githubusercontent.com/freeKC/VORQALUX/main/<chemin>` dans tous les fichiers
   texte suivis (EXTENSIONS_TEXTE), blocs de code compris : le chemin existe dans l'arbre, et
   l'ancre d'un `.md` est vérifiée comme au point 1. Les liens vers les versions publiées
   (`…/VORQALUX/releases…`) ne dépendent pas de l'arbre : comptés, non vérifiés localement. Un
   chemin qui contient un gabarit (`$`, `{`, `<`, `*`) est compté à part, non vérifié.
3. Tables de chemins : chaque valeur de `repo_paths` de `site/data/site.json` ; dans
   `docs/sdk/paths.json`, chaque chemin de `repo`, `reference_texts`, `site_data` et
   `minimal_examples`, et chaque motif de `compiled_sources` et `excluded_from_public_export` vise
   au moins un fichier suivi (un motif d'exclusion qui ne vise plus rien ne protège plus rien) ;
   dans `site/data/targets.json`, les `paths` (et ceux des `prototypes`) et les `source`
   d'exemple des SDK, les `source_path` des cibles ; dans tout fichier de `site/data/`, toute
   valeur « @clé/suite » dont la clé est dans `repo_paths`.
4. Références du site au dépôt : `{{repo:…}}`, `{{repo-path:…}}` et `{{report:NOM}}` des pages
   (`site/content/`, `site/templates/`), et les « @clé » écrits en dur dans `site/build.py`.
5. Anciens chemins : chaque emplacement quitté lors du rangement du dépôt (table ANCIENS_CHEMINS)
   ne doit plus être cité dans un fichier texte suivi, sous aucune forme d'écriture d'un chemin
   (FORMES : début de chemin, derrière une variable, chemin absolu, relatif, argument de cd,
   jointure de code). Sont admis : les fichiers nommés, avec leur raison, dans EXEMPTIONS et
   EXEMPTIONS_ANCIENS (journaux datés, documents privés datés, modes d'emploi des séances closes,
   table du contrôle) ; les sections de SECTIONS_ADMISES (sections figées par un registre, passages
   qui nomment exprès un chemin d'époque) ; la forme courte dans un fichier placé directement dans
   le dossier d'arrivée.
6. Sections figées : chaque empreinte de texte d'un registre de research/reports/data
   (« textes_empreintes » : chemin, titre de section, SHA-256 du texte en fins de ligne LF) est
   recalculée sur l'arbre ; une section figée retouchée est un échec.
7. Contrôle à vide : aucun fichier suivi, aucune page .md lue, une exemption qui ne vise aucun
   fichier suivi ou une section admise introuvable sont des échecs.

`--surcouche DOSSIER` : les fichiers de ce dossier sont contrôlés comme s'ils étaient à la
racine du dépôt (README publics, LICENSE, NOTICE, SECURITY.md écrits par l'export), et ils
deviennent des cibles valides. Sans l'option, un lien vers l'un des fichiers que l'export écrit
à la racine (EXPORTES_A_LA_RACINE) est admis sans vérifier son ancre, et compté à part.

`--public LISTE` : fichier de motifs d'exclusion de l'export public, un par ligne (lignes vides
et `#` ignorées). Syntaxe : `*` et `?` restent dans un segment, `**` traverse les dossiers, un
motif sans `/` ne vise que la racine, un `/` final vise un dossier et tout son contenu ; un
chemin est exclu si lui-même ou l'un de ses dossiers parents correspond. Avec l'option, un lien
d'un fichier public (non exclu) vers un fichier exclu est un échec, comme une valeur des tables
du site (point 3 et 4) qui vise un fichier exclu, et comme un motif qui ne vise aucun fichier
suivi. Sans l'option, ce contrôle n'a pas lieu.

Exemptions : la table EXEMPTIONS, explicite et commentée, nomme des fichiers dont le contenu est
figé (pièces versées et registres sous `reports/data`, kit d'origine sous empreinte, notes de
versions passées). Leurs liens sont vérifiés quand même ; un lien cassé y est compté au bilan
(nombre de fichiers exemptés et de liens cassés, par raison) sans faire échouer le contrôle.
`--detail` les liste un par un.

Lancement : `python -I -B -X utf8 tools/check_links.py [--surcouche DOSSIER] [--public LISTE]
[--detail] [--racine DOSSIER]`. La dernière ligne dit « tout passe » ou le nombre d'échecs.
Codes de retour : 0 si tout passe, 1 s'il reste un lien cassé hors exemption, 2 pour une entrée
illisible (dépôt git, JSON, dossier ou liste absents, motif non pris en charge). Bibliothèque
standard et git seulement ; aucune écriture.
"""

import argparse
import fnmatch
import hashlib
import json
import posixpath
import re
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path
from urllib.parse import unquote

RACINE = Path(__file__).resolve().parent.parent

# Fichiers texte où chercher les liens GitHub (point 2).
EXTENSIONS_TEXTE = {".md", ".html", ".json", ".py", ".sh", ".mjs", ".js", ".kt", ".kts", ".swift",
                    ".rs", ".yaml", ".yml", ".iss", ".txt", ".xml", ".toml", ".h", ".c", ".csv",
                    ".tsv", ".gradle", ".properties", ".ps1", ".bat", ".cmd"}
# Fichiers que l'export public écrit à la racine (publication/surcouche), absents de l'arbre
# privé : sans --surcouche, un lien vers eux est admis et compté à part (même liste que
# site/build.py, Builder.repo_url).
EXPORTES_A_LA_RACINE = ("LICENSE", "NOTICE", "README.md", "README.fr.md", "SECURITY.md")
# Valeurs de {{repo:…}} qui visent des pages de GitHub, pas l'arbre (site/build.py).
PAGES_GITHUB = ("issues", "releases", "security")

# Exemptions : (motif fnmatch sur le chemin du fichier SOURCE, raison). Le lien est vérifié et
# compté ; un lien cassé y est non bloquant. Chaque ligne dit pourquoi le fichier ne se retouche
# pas. Jamais un dossier entier sans raison écrite ici.
EXEMPTIONS = [
    # Pièces versées des séances et des campagnes de mesure (scripts, journaux, notes recopiées
    # telles qu'elles ont servi) et registres préenregistrés (registre_*.json) dont le SHA-256 est
    # publié : leurs chemins sont ceux du commit qu'ils citent, ils ne se corrigent pas.
    ("research/reports/data/*", "pièces versées et registres figés sous reports/data"),
    # Kit d'origine : contenu figé par SHA256SUMS.txt (les fichiers qu'il liste, rien d'autre).
    ("docs/spec/DOSSIER.md", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/RECHERCHE_V2.md", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/RECHERCHE_V3.md", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/BENCHMARK.md", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/QUALIFICATION_V3.md", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/*.txt", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/*.csv", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/*_vectors.py", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("docs/spec/fixtures/*", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    ("README_AGENT*.md", "kit d'origine, contenu figé par SHA256SUMS.txt"),
    # Outillage des séances closes H et I (dossiers entiers) et script de conduite de la séance G :
    # les scripts de séance sont consignés par SHA-256 dans registre_H.json (« outils_seance ») et
    # registre_I.json, identiques à l'octet à leur registre, sauf test_seance_H.sh, retouché avant
    # le rangement. Chaque dossier est gardé entier : ses essais (test_seance_H.sh,
    # test_seance_I.sh) éprouvent ces scripts tels quels. Ils attendent l'arbre d'avant le
    # rangement et se rejouent au commit cité par leur registre.
    ("*lab/tools/seanceH/*", "outillage de séance close, figé par le SHA-256 de son registre"),
    ("*lab/tools/seanceI/*", "outillage de séance close, figé par le SHA-256 de son registre"),
    ("*lab/tools/seanceG/conduite_G.sh", "outillage de séance close, figé par le SHA-256 de son registre"),
    # Plan de la séance G, dont le SHA-256 est consigné dans registre_G.json (l'en-tête de son
    # générateur plan_g.py, qui le reproduit, est une section de SECTIONS_ADMISES).
    ("*lab/campaigns/seanceG/plan_G.tsv", "plan de séance figé par le SHA-256 de registre_G.json"),
    # Notes des versions déjà livrées (copies privées) : elles décrivent l'arbre du tag publié.
    ("releases/*", "notes de versions passées, arbre du tag publié"),
]

# Anciens chemins (rangement du dépôt, 2026-12-17). Chaque entrée : motif de l'emplacement quitté
# (écrit comme il commence un chemin), nouvel emplacement, dossier d'arrivée. Le motif est cherché
# sous toutes les formes d'écriture d'un chemin (FORMES) : début de chemin (ni lettre, ni « . »,
# ni « / », ni « - » avant lui), derrière une variable quelconque ($depot/…, ${x}/…, X + "/…"),
# chemin absolu d'une copie du dépôt (…/VORQALUX_V3/…), relatif (../../…), argument de cd, et
# chemin reconstruit d'une jointure de code (os.path.join(…), Path(…) / "…", .join("…")).
# Un fichier placé directement dans le dossier d'arrivée y cite légitimement la forme courte
# (research/README.md : « lab/ » ; docs/spec/README.md : « fixtures/ ») : la règle ne s'y applique
# pas. Les noms des documents du kit (DOSSIER.md, BENCHMARK.md…) et de ses programmes cités comme
# sources ne sont pas des chemins : seuls les chemins de fixtures/ sont suivis.
SCRIPTS_RECHERCHE = (r"ff1_bench_phone\.sh|ff1_croise\.sh|ff1_croise_txlog\.py|ff1_rx_phone\.sh|"
                     r"ff1h_croise\.sh|ff1h_croise_bilan\.py|mc_rx_phone\.sh|web_rx_mesure\.mjs|"
                     r"study\b|confort_visuel\b")
ANCIENS_CHEMINS = [
    (r"fixtures/(?:(?:v1|research_v2|research_v3)\.json|\*)", "docs/spec/fixtures/", "docs/spec"),
    (r"tools/(?:" + SCRIPTS_RECHERCHE + ")", "research/tools/", "research"),
    (r"lab/", "research/lab/", "research"),
    (r"docs/reports\b", "research/reports", "research"),
    (r"docs/MATRIX\.md", "research/MATRIX.md", "research"),
]
FORMES = {
    "début": r"(?<![\w./-])",
    "variable": r"(?:\$\{?\w+\}?\"?/|\b\w+ \+ [\"']/)",
    "absolu": r"VORQALUX_V3[/\\]",
    "relatif": r"(?<![\w.])(?:\.\./)+",
}
# Argument de cd : le dossier du labo seul (cd lab, cd "$depot"/lab).
RE_CD_LAB = re.compile(r"\bcd\s+(?:\"?\$\{?\w+\}?\"?/)?lab(?![\w./-])")
# Jointures : appel os.path.join(…), chaîne pathlib « "a" / "b" », chaîne .join("a").join("b").
RE_LITTERAL = re.compile(r"[\"']([\w.*-]+)[\"']")
RE_JOINTURES = [
    re.compile(r"os\.path\.join\(([^()]*)\)"),
    re.compile(r"(?:[\"'][\w.*-]+[\"']\s*\)?\s*/\s*)+[\"'][\w.*-]+[\"']"),
    re.compile(r"(?:\.join\(\s*[\"'][\w./*-]+[\"']\s*\)\s*){2,}"),
]
# Correspondance ancien préfixe → nouveau, pour relire les empreintes de texte des registres.
PREFIXES = [("docs/reports/", "research/reports/"), ("docs/MATRIX.md", "research/MATRIX.md"),
            ("lab/", "research/lab/"), ("fixtures/", "docs/spec/fixtures/")]
# Fichiers où un ancien chemin reste admis (en plus de EXEMPTIONS), chacun avec sa raison.
EXEMPTIONS_ANCIENS = [
    ("CHANGELOG.md", "journal des versions passées : chaque entrée décrit l'arbre de sa date"),
    ("STATUS.md", "journal d'état privé, entrées datées"),
    ("docs/backlog.csv", "backlog vivant privé : l'historique de chaque ligne garde ses chemins"),
    ("docs/DIRECTIVE_*", "directives datées du propriétaire (privées)"),
    ("docs/product/*", "documents de pilotage privés et datés : citations mises à jour au "
                       "rangement, récits et états datés laissés tels quels"),
    # Modes d'emploi des séances closes, laissés dans l'état de leur séance avec une note datée en
    # tête : leurs commandes valent au dernier commit d'avant le rangement.
    ("research/reports/G_seance_mode_emploi.md", "mode d'emploi d'une séance close, état d'origine"),
    ("research/reports/H_seance_mode_emploi.md", "mode d'emploi d'une séance close, état d'origine"),
    ("research/reports/I_seance_mode_emploi.md", "mode d'emploi d'une séance close, état d'origine"),
    ("research/lab/docs/SEANCE_G.md", "mode d'emploi d'une séance close, état d'origine"),
    ("research/reports/FF1_seanceB_procedure.md", "mode d'emploi d'une séance close, état d'origine"),
    ("tools/check_links.py", "table des anciens chemins elle-même"),
    ("tools/test_check_links.py", "essais du contrôle (anciens chemins écrits exprès)"),
]
# Sections où un ancien chemin reste admis, dans un fichier par ailleurs contrôlé : (fichier,
# texte de la ligne de début, fin, raison). Fin : "titre" (titre Markdown de niveau 1 à 3
# suivant, comme la section d'un registre), un texte (première ligne suivante qui le contient,
# incluse) ou None (la ligne de début seule).
SECTIONS_ADMISES = [
    ("docs/adr/0013-comparaison-des-architectures-multiresolution.md", "### Rév. j ", "titre",
     "section figée : SHA-256 de son texte dans registre_G.json (« ADR 0013 Rév. j »)"),
    ("research/reports/ARCHITECTURES_plan.md", "### R-9 ", "titre",
     "section figée : SHA-256 de son texte dans registre_G.json (« ARCHITECTURES_plan.md R-9 »)"),
    ("research/lab/tools/seanceG/plan_g.py", 'ENTETE = """', '"""',
     "en-tête recopié à l'octet dans plan_G.tsv, figé par registre_G.json"),
    ("research/lab/tools/test_seance.py", "# Registre figé : il nomme le chemin du commit de la séance G",
     'ff1h_croise_bilan.py", reg["git"]["chemins_suivis"]',
     "essai du registre G figé, qui nomme le chemin d'époque"),
    ("research/lab/tools/test_seance.py", "# geler_registre_G.py est une pièce versée, figée",
     'self.assertIn("tout concorde", p.stdout)',
     "vérification de la pièce figée sur les fichiers du commit de son registre, chemins d'époque"),
    ("research/reports/FF1_seanceB.md", "/VORQALUX_V3/docs/reports/data/ff1_seanceB", None,
     "commande datée de la séance B, chemin absolu de son poste"),
]

RE_FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
RE_COMMENTAIRE = re.compile(r"<!--.*?-->", re.S)
RE_CODE_EN_LIGNE = re.compile(r"(`+)(?:(?!\1).)+?\1")
RE_REFERENCE = re.compile(r"^ {0,3}\[([^\]^][^\]]*)\]:\s*(<[^>]*>|\S+)")
RE_HTML = re.compile(r"<(?:a|img|source|link)\b[^>]*?\s(?:href|src)\s*=\s*[\"']([^\"']+)[\"']", re.I)
RE_SCHEMA = re.compile(r"^[A-Za-z][A-Za-z0-9+.\-]*:")
FIN_URL = r"[^\s)\]\"'`<>|\\]*"
RE_GITHUB = re.compile(r"https://github\.com/(?i:freekc/vorqalux)/(?:blob|tree)/main"
                       rf"(?![\w.\-])(/{FIN_URL})?")
RE_RAW = re.compile(r"https://raw\.githubusercontent\.com/(?i:freekc/vorqalux)/(?:refs/heads/)?main"
                    rf"(?![\w.\-])(/{FIN_URL})?")
RE_RELEASES = re.compile(r"https://github\.com/(?i:freekc/vorqalux)/releases\b")
RE_SITE = re.compile(r"\{\{(repo|repo-path|report):([^}|\s]+)")
SITE = "références du site au dépôt"
RE_CLE_EN_DUR = re.compile(r"[\"'](@[\w-]+(?:/[^\"'\s]*)?)[\"']")


class ErreurEntree(Exception):
    pass


def lire(chemin):
    try:
        return chemin.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as e:
        raise ErreurEntree(f"{chemin} : {e}") from e


def charger_json(chemin):
    try:
        return json.loads(lire(chemin))
    except json.JSONDecodeError as e:
        raise ErreurEntree(f"{chemin} : JSON illisible ({e})") from e


# --- Ancres à la manière de GitHub ----------------------------------------------------------


def slug(titre):
    """Ancre GitHub d'un titre : texte rendu (liens, images, code, balises, emphase retirés),
    minuscules, tout ce qui n'est ni lettre, ni chiffre, ni `-`, ni `_`, ni espace retiré, chaque
    espace changé en tiret."""
    t = titre.strip()
    t = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", t)
    t = re.sub(r"<[^>]+>", "", t)
    t = t.replace("`", "")
    t = re.sub(r"(\*\*|__)(.+?)\1", r"\2", t)
    t = re.sub(r"(?<![\w*])[*_](.+?)[*_](?![\w*])", r"\1", t)
    t = t.lower()
    t = re.sub(r"[^\w\- ]", "", t)
    return t.replace(" ", "-")


def lignes_hors_code(texte):
    """Lignes du texte, blocs de code délimités vidés, commentaires HTML vidés (numéros de ligne
    conservés)."""
    lignes = texte.split("\n")
    i, fence = 0, None
    for i, l in enumerate(lignes):
        m = RE_FENCE.match(l)
        if fence is None and m:
            fence = m.group(1)
            lignes[i] = ""
        elif fence is not None:
            if re.match(rf"^ {{0,3}}{re.escape(fence[0])}{{{len(fence)},}}\s*$", l):
                fence = None
            lignes[i] = ""
    texte = "\n".join(lignes)
    texte = RE_COMMENTAIRE.sub(lambda m: "\n" * m.group(0).count("\n"), texte)
    return texte.split("\n")


def ancres_de_texte(texte):
    lignes = [l.rstrip("\r") for l in lignes_hors_code(texte)]
    vues, res = Counter(), set()

    def ajoute(titre):
        a = slug(titre)
        n = vues[a]
        vues[a] += 1
        res.add(a if n == 0 else f"{a}-{n}")

    for i, l in enumerate(lignes):
        m = re.match(r"^ {0,3}#{1,6}[ \t]+(.+?)(?:[ \t]+#+)?[ \t]*$", l)
        if m:
            ajoute(m.group(1))
        elif (i + 1 < len(lignes) and l.strip() and not l.lstrip().startswith(("|", "-", "*", ">"))
              and re.match(r"^ {0,3}(=+|-+)[ \t]*$", lignes[i + 1])):
            ajoute(l)
        for m in re.finditer(r"<[a-z][^>]*?\s(?:id|name)\s*=\s*[\"']([^\"']+)[\"']", l, re.I):
            res.add(m.group(1))
    return res


# --- Liens d'une page Markdown --------------------------------------------------------------


def cible_entre_parentheses(ligne, debut):
    """Cible d'un lien en ligne qui commence à `debut` (juste après « ]( »), ou None."""
    while debut < len(ligne) and ligne[debut] in " \t":
        debut += 1
    if debut < len(ligne) and ligne[debut] == "<":
        fin = ligne.find(">", debut)
        return None if fin < 0 else ligne[debut + 1:fin]
    profondeur, j = 0, debut
    while j < len(ligne):
        c = ligne[j]
        if c in " \t":
            break
        if c == "(":
            profondeur += 1
        elif c == ")":
            if profondeur == 0:
                break
            profondeur -= 1
        j += 1
    return ligne[debut:j] if j > debut else None


def liens_md(texte):
    """(numéro de ligne, cible) des liens relatifs ou non d'une page Markdown."""
    for n, ligne in enumerate(lignes_hors_code(texte), 1):
        ligne = RE_CODE_EN_LIGNE.sub(lambda m: " " * len(m.group(0)), ligne)
        for m in re.finditer(r"\]\(", ligne):
            c = cible_entre_parentheses(ligne, m.end())
            if c:
                yield n, c
        m = RE_REFERENCE.match(ligne)
        if m:
            yield n, m.group(2).strip("<>")
        for m in RE_HTML.finditer(ligne):
            yield n, m.group(1)


# --- Motifs d'exclusion de l'export public --------------------------------------------------


def motif_vers_regex(motif):
    m = motif.strip()
    if m.startswith("!"):
        raise ErreurEntree(f"motif d'exclusion non pris en charge (négation) : {motif}")
    dossier = m.endswith("/")
    m = m.strip("/")
    # Expression ancrée au début du chemin et « * » arrêté au « / » : un motif sans « / » ne vise
    # que la racine, sans traitement particulier.
    res, i = "", 0
    while i < len(m):
        if m.startswith("**/", i):
            res += "(?:.*/)?"
            i += 3
        elif m.startswith("**", i):
            res += ".*"
            i += 2
        elif m[i] == "*":
            res += "[^/]*"
            i += 1
        elif m[i] == "?":
            res += "[^/]"
            i += 1
        else:
            res += re.escape(m[i])
            i += 1
    return re.compile(res + ("(?:/.*)?" if dossier else "") + r"\Z"), dossier


class Public:
    def __init__(self, chemin):
        self.motifs = []
        for ligne in lire(chemin).splitlines():
            if ligne.strip() and not ligne.lstrip().startswith("#"):
                self.motifs.append((ligne.strip(),) + motif_vers_regex(ligne))

    def motif_de(self, rel):
        """Motif qui exclut `rel` (le chemin ou l'un de ses dossiers parents), ou None."""
        parties = rel.split("/")
        prefixes = ["/".join(parties[:k]) for k in range(1, len(parties) + 1)]
        for texte, rx, _ in self.motifs:
            if any(rx.match(p) for p in prefixes):
                return texte
        return None


# --- Contrôle --------------------------------------------------------------------------------


class Controle:
    def __init__(self, racine, surcouche, public, detail):
        self.racine = racine
        self.detail = detail
        p = subprocess.run(["git", "-C", str(racine), "ls-files", "-z"], capture_output=True)
        if p.returncode != 0:
            raise ErreurEntree(f"{racine} : pas un dépôt git lisible")
        self.suivis = {f for f in p.stdout.decode("utf-8").split("\0") if f}
        self.sources = {f: racine / f for f in self.suivis}
        self.surcouche = {}
        if surcouche is not None:
            if not surcouche.is_dir():
                raise ErreurEntree(f"--surcouche : {surcouche} n'est pas un dossier")
            for f in sorted(surcouche.rglob("*")):
                if f.is_file():
                    rel = f.relative_to(surcouche).as_posix()
                    self.surcouche[rel] = f
                    self.sources[rel] = f
            self.suivis |= set(self.surcouche)
        self.dossiers = {""}
        for f in self.suivis:
            parties = f.split("/")
            for k in range(1, len(parties)):
                self.dossiers.add("/".join(parties[:k]))
        self.public = Public(public) if public is not None else None
        self.compte = Counter()
        self.echecs = []
        self.exemptes = defaultdict(list)  # raison -> [échecs]
        self.fichiers_exemptes = defaultdict(set)
        self.cache_ancres = {}
        self.sections_vues = set()

    # Outils

    def exemption(self, rel):
        if rel in self.surcouche:
            return None
        return next((raison for motif, raison in EXEMPTIONS if fnmatch.fnmatch(rel, motif)), None)

    def nature(self, rel):
        rel = rel.strip("/")
        if rel in self.suivis:
            return "fichier"
        if rel in self.dossiers:
            return "dossier"
        return None

    def ancres(self, rel):
        if rel not in self.cache_ancres:
            self.cache_ancres[rel] = ancres_de_texte(lire(self.sources[rel]))
        return self.cache_ancres[rel]

    def signale(self, source, message):
        raison = self.exemption(source) if source else None
        if raison:
            self.exemptes[raison].append(message)
        else:
            self.echecs.append(message)

    def publicite(self, source, cible, ou):
        """Avec --public : lien d'un fichier public (ou du site, source None) vers un exclu."""
        if self.public is None or (source and self.public.motif_de(source)):
            return
        motif = self.public.motif_de(cible)
        if motif:
            self.signale(source, f"{ou} : cible {cible} exclue de l'export public (motif « {motif} »)")

    def verifie_chemin(self, source, rel, frag, ou, categorie):
        """Cible `rel` (relative à la racine) et ancre `frag` ; compte et signale."""
        self.compte[categorie] += 1
        rel = rel.strip("/")
        nature = self.nature(rel)
        if nature is None and rel in EXPORTES_A_LA_RACINE and not self.surcouche:
            self.compte["vers un fichier écrit par l'export (non vérifié sans --surcouche)"] += 1
            return
        if nature is None:
            self.signale(source, f"{ou} : cible absente du dépôt ({rel or '.'})")
            return
        self.publicite(source, rel, ou)
        if frag and nature == "fichier" and rel.lower().endswith(".md"):
            self.compte[f"{categorie}, ancres vérifiées"] += 1
            frag = unquote(frag)
            ancres = self.ancres(rel)
            if frag not in ancres and frag.lower() not in ancres:
                self.signale(source, f"{ou} : ancre « #{frag} » absente de {rel}")

    # 1. Liens relatifs des .md

    def liens_relatifs(self):
        for rel in sorted(self.sources):
            if not rel.lower().endswith(".md"):
                continue
            self.compte["pages .md lues"] += 1
            if self.exemption(rel):
                self.fichiers_exemptes[self.exemption(rel)].add(rel)
            dossier = posixpath.dirname(rel)
            for n, cible in liens_md(lire(self.sources[rel])):
                if RE_SCHEMA.match(cible) or cible.startswith("//"):
                    continue
                ou = f"{rel}:{n} : lien « {cible} »"
                if any(c in cible for c in "${}") or cible.startswith("<"):
                    self.compte["liens relatifs .md à gabarit (non vérifiés)"] += 1
                    continue
                chemin, _, frag = cible.partition("#")
                chemin = unquote(chemin.split("?")[0])
                if not chemin:
                    self.verifie_chemin(rel, rel, frag, ou, "liens relatifs .md")
                    continue
                if chemin.startswith("/"):
                    cible_rel = posixpath.normpath(chemin.lstrip("/"))
                else:
                    cible_rel = posixpath.normpath(posixpath.join(dossier, chemin))
                if cible_rel == "..":
                    cible_rel = "../"
                if cible_rel.startswith("../"):
                    self.compte["liens relatifs .md"] += 1
                    self.signale(rel, f"{ou} : cible hors du dépôt")
                    continue
                self.verifie_chemin(rel, "" if cible_rel == "." else cible_rel, frag, ou,
                                    "liens relatifs .md")

    # 2. Liens GitHub vers main

    def liens_github(self):
        for rel in sorted(self.sources):
            if Path(rel).suffix.lower() not in EXTENSIONS_TEXTE and rel not in self.surcouche:
                continue
            try:
                texte = lire(self.sources[rel])
            except ErreurEntree:
                continue  # binaire sous une extension texte : rien à chercher
            if "VORQALUX" not in texte and "vorqalux" not in texte.lower():
                continue
            if self.exemption(rel):
                self.fichiers_exemptes[self.exemption(rel)].add(rel)
            self.compte["liens vers les versions publiées (non vérifiés localement)"] += len(
                RE_RELEASES.findall(texte))
            for rx in (RE_GITHUB, RE_RAW):
                for m in rx.finditer(texte):
                    n = texte.count("\n", 0, m.start()) + 1
                    chemin = (m.group(1) or "").rstrip(".,;:!?*")
                    ou = f"{rel}:{n} : {m.group(0).rstrip('.,;:!?*')}"
                    suite = texte[m.end():m.end() + 1]
                    if any(c in chemin for c in "${}<>*") or (suite and suite in "<{$*"):
                        self.compte["liens GitHub à gabarit (non vérifiés)"] += 1
                        continue
                    chemin, _, frag = chemin.partition("#")
                    chemin = unquote(chemin.split("?")[0])
                    self.verifie_chemin(rel, chemin, frag, ou, "liens GitHub vers main")

    # 3. Tables de chemins

    def tables(self):
        site_json = self.racine / "site" / "data" / "site.json"
        repo_paths = {}
        if site_json.is_file():
            repo_paths = charger_json(site_json).get("repo_paths") or {}
            for cle, val in repo_paths.items():
                self.verifie_chemin(None, val, "", f"site/data/site.json repo_paths « {cle} »",
                                    "tables de chemins")
        self.repo_paths = repo_paths

        table = self.racine / "docs" / "sdk" / "paths.json"
        if table.is_file():
            t = charger_json(table)
            ou = "docs/sdk/paths.json"
            for cle, val in (t.get("repo") or {}).items():
                self.verifie_chemin(None, val, "", f"{ou} repo « {cle} »", "tables de chemins")
            for val in t.get("reference_texts") or []:
                self.verifie_chemin(None, val, "", f"{ou} reference_texts", "tables de chemins")
            if t.get("site_data"):
                self.verifie_chemin(None, t["site_data"], "", f"{ou} site_data", "tables de chemins")
            for cle, val in (t.get("minimal_examples") or {}).items():
                self.verifie_chemin(None, val, "", f"{ou} minimal_examples « {cle} »",
                                    "tables de chemins")
            # Motifs à la manière de check_sdk_docs.py (fnmatch, « * » traverse les dossiers).
            for cle in ("compiled_sources", "excluded_from_public_export"):
                for motif in t.get(cle) or []:
                    self.compte["tables de chemins"] += 1
                    if not any(fnmatch.fnmatch(f, motif) for f in self.suivis):
                        self.echecs.append(f"{ou} {cle} : le motif « {motif} » ne vise aucun "
                                           "fichier suivi")

        cibles = self.racine / "site" / "data" / "targets.json"
        if cibles.is_file():
            t = charger_json(cibles)
            ou = "site/data/targets.json"
            for s in t.get("sdk") or []:
                for p in s.get("paths") or []:
                    self.chemin_du_site(p, f"{ou} sdk « {s.get('id')} » paths")
                for proto in s.get("prototypes") or []:
                    for p in proto.get("paths") or []:
                        self.chemin_du_site(p, f"{ou} sdk « {s.get('id')} » prototypes")
                for ex in s.get("examples") or []:
                    if ex.get("source"):
                        self.chemin_du_site(ex["source"], f"{ou} sdk « {s.get('id')} » exemple",
                                            ex.get("pending_ref"))
            for c in t.get("targets") or []:
                if c.get("source_path"):
                    self.chemin_du_site(c["source_path"], f"{ou} cible « {c.get('id')} » source_path")
        donnees = self.racine / "site" / "data"
        if donnees.is_dir():
            for f in sorted(donnees.glob("*.json")):
                rel = f.relative_to(self.racine).as_posix()
                if rel not in self.suivis:
                    continue
                for val in chaines(charger_json(f)):
                    m = re.fullmatch(r"@([\w-]+)(/\S*)?", val)
                    if m and m.group(1) in self.repo_paths and rel != "site/data/targets.json":
                        self.chemin_du_site(val, f"{rel} « {val} »")

    def chemin_du_site(self, valeur, ou, pending=None, categorie="tables de chemins"):
        valeur = valeur.strip("/")
        if any(c in valeur for c in "{}$"):
            self.compte["chemins du site à gabarit (non vérifiés)"] += 1
            return
        if valeur.startswith("@"):
            cle, _, reste = valeur[1:].partition("/")
            if cle not in self.repo_paths:
                self.compte[categorie] += 1
                self.echecs.append(f"{ou} : clé @{cle} absente de repo_paths (site/data/site.json)")
                return
            valeur = self.repo_paths[cle] + ("/" + reste if reste else "")
        if pending and self.nature(valeur) is None:
            self.compte["chemins du site en attente de fusion (pending_ref, non vérifiés)"] += 1
            return
        self.verifie_chemin(None, valeur, "", f"{ou} ({valeur})", categorie)

    # 4. Références du site au dépôt

    def site(self):
        for rel in sorted(self.suivis):
            if not (rel.startswith(("site/content/", "site/templates/")) and rel.endswith(".html")):
                continue
            texte = lire(self.sources[rel])
            for m in RE_SITE.finditer(texte):
                n = texte.count("\n", 0, m.start()) + 1
                genre, arg = m.group(1), m.group(2)
                ou = f"{rel}:{n} : {{{{{genre}:{arg}}}}}"
                if genre == "report":
                    self.chemin_du_site(f"@reports/{arg}.md", ou, categorie=SITE)
                elif arg in PAGES_GITHUB or arg.startswith(("issues/", "releases/")):
                    self.compte["références du site à une page GitHub (non vérifiées)"] += 1
                else:
                    self.chemin_du_site(arg, ou, categorie=SITE)
        build = self.racine / "site" / "build.py"
        if "site/build.py" in self.suivis:
            texte = lire(build)
            for m in RE_CLE_EN_DUR.finditer(texte):
                cle = m.group(1)[1:].split("/")[0]
                if cle in self.repo_paths:
                    n = texte.count("\n", 0, m.start()) + 1
                    self.chemin_du_site(m.group(1), f"site/build.py:{n} : « {m.group(1)} »",
                                        categorie=SITE)

    # 5. Anciens chemins

    def lignes_admises(self, rel, lignes):
        """Numéros de ligne (1…) des sections de SECTIONS_ADMISES dans ce fichier."""
        admises = set()
        for motif, debut, fin, raison in SECTIONS_ADMISES:
            if not fnmatch.fnmatch(rel, motif):
                continue
            starts = [k for k, l in enumerate(lignes) if debut in l]
            if not starts:
                continue
            self.sections_vues.add((motif, debut))
            for k in starts:
                f = k
                if fin == "titre":
                    f = next((x - 1 for x in range(k + 1, len(lignes))
                              if re.match(r"^#{1,3} ", lignes[x])), len(lignes) - 1)
                elif fin is not None:
                    f = next((x for x in range(k + 1, len(lignes)) if fin in lignes[x]), len(lignes) - 1)
                admises.update(range(k + 1, f + 2))
                self.compte[f"lignes de sections admises ({raison})"] += f - k + 1
        return admises

    def anciens(self):
        regles = []
        for ancien, nouveau, arrivee in ANCIENS_CHEMINS:
            formes = [(nom, re.compile(prefixe + ancien)) for nom, prefixe in FORMES.items()]
            regles.append((ancien, nouveau, arrivee, formes, re.compile("^" + ancien)))
        for rel in sorted(self.sources):
            if Path(rel).suffix.lower() not in EXTENSIONS_TEXTE and rel not in self.surcouche:
                continue
            raison = self.exemption(rel) or next(
                (r for m, r in EXEMPTIONS_ANCIENS if fnmatch.fnmatch(rel, m)), None)
            if raison:
                self.fichiers_exemptes[raison].add(rel)
                continue
            try:
                texte = lire(self.sources[rel])
            except ErreurEntree:
                continue
            self.compte["fichiers examinés pour les anciens chemins"] += 1
            admises = self.lignes_admises(rel, texte.split("\n"))
            dossier = posixpath.dirname(rel)
            trouves = []
            for ancien, nouveau, arrivee, formes, au_debut in regles:
                if dossier == arrivee:
                    continue
                for nom, rx in formes:
                    if nom == "relatif" and rel.startswith(arrivee + "/"):
                        continue
                    trouves += [(m.start(), m.group(0), nouveau) for m in rx.finditer(texte)]
                if ancien == "lab/":
                    trouves += [(m.start(), m.group(0), nouveau) for m in RE_CD_LAB.finditer(texte)]
            for rx in RE_JOINTURES:
                for m in rx.finditer(texte):
                    segments = RE_LITTERAL.findall(m.group(1) if rx.groups else m.group(0))
                    chemin = "/".join(segments)
                    for ancien, nouveau, arrivee, formes, au_debut in regles:
                        if dossier != arrivee and au_debut.match(chemin + "/"):
                            trouves.append((m.start(), f"{m.group(0).strip()} → {chemin}", nouveau))
            for pos, vu, nouveau in sorted(set(trouves)):
                n = texte.count("\n", 0, pos) + 1
                if n in admises:
                    self.compte["anciens chemins admis dans une section figée"] += 1
                    continue
                self.echecs.append(f"{rel}:{n} : ancien chemin « {vu} » (désormais sous {nouveau})")

    # 6. Sections de texte figées par un registre

    def sections_figees(self):
        """Empreintes de texte des registres (« textes_empreintes » : chemin d'époque, titre de
        section, SHA-256 du texte en fins de ligne LF) recalculées sur l'arbre : une section figée
        retouchée est un échec."""
        for rel in sorted(self.suivis):
            if not (rel.startswith("research/reports/data/") and rel.endswith(".json")
                    and posixpath.basename(rel).startswith("registre")):
                continue
            try:
                textes = charger_json(self.racine / rel).get("textes_empreintes") or {}
            except (ErreurEntree, AttributeError):
                continue
            for nom, e in textes.items():
                chemin = e.get("chemin", "")
                for avant, apres in PREFIXES:
                    if chemin.startswith(avant):
                        chemin = apres + chemin[len(avant):]
                        break
                self.compte["sections de texte figées recalculées"] += 1
                try:
                    texte = lire(self.racine / chemin).replace("\r\n", "\n")
                except ErreurEntree:
                    self.echecs.append(f"{rel} « {nom} » : {chemin} introuvable")
                    continue
                k = texte.find("\n" + e.get("section", "") + " ")
                if k < 0:
                    self.echecs.append(f"{rel} « {nom} » : section « {e.get('section')} » absente de {chemin}")
                    continue
                m = re.search(r"\n#{1,3} ", texte[k + 1:])
                section = texte[k + 1:k + 1 + m.start()] if m else texte[k + 1:]
                if hashlib.sha256(section.encode("utf-8")).hexdigest() != e.get("sha256"):
                    self.echecs.append(f"{rel} « {nom} » : section « {e.get('section')} » de {chemin} "
                                       "retouchée (SHA-256 différent du registre)")

    # 7. Contrôle à vide : aucun fichier, ou exemption qui ne vise plus rien

    def a_vide(self):
        if not self.suivis:
            self.echecs.append("aucun fichier suivi par git : contrôle à vide")
        elif not self.compte["pages .md lues"]:
            self.echecs.append("aucune page .md lue : contrôle à vide")
        for motif, raison in EXEMPTIONS + EXEMPTIONS_ANCIENS:
            if not any(fnmatch.fnmatch(f, motif) for f in self.suivis):
                self.echecs.append(f"exemption sans effet (aucun fichier suivi) : {motif} ({raison})")
        for motif, debut, _, raison in SECTIONS_ADMISES:
            if (motif, debut) not in self.sections_vues:
                self.echecs.append(f"section admise sans effet (introuvable) : {motif} « {debut} » ({raison})")

    def motifs_publics(self):
        if self.public is None:
            return
        for texte, rx, _ in self.public.motifs:
            self.compte["motifs d'exclusion de l'export"] += 1
            if not any(rx.match(p) for p in self.suivis | self.dossiers if p):
                self.echecs.append(f"--public : le motif « {texte} » ne vise aucun fichier suivi")

    def lancer(self):
        self.liens_relatifs()
        self.liens_github()
        self.tables()
        self.site()
        self.anciens()
        self.sections_figees()
        self.a_vide()
        self.motifs_publics()


def chaines(valeur):
    if isinstance(valeur, str):
        yield valeur
    elif isinstance(valeur, dict):
        for v in valeur.values():
            yield from chaines(v)
    elif isinstance(valeur, list):
        for v in valeur:
            yield from chaines(v)


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--racine", type=Path, default=RACINE, help="racine du dépôt (essais)")
    ap.add_argument("--surcouche", type=Path, default=None,
                    help="dossier dont les fichiers sont contrôlés comme s'ils étaient à la racine")
    ap.add_argument("--public", type=Path, default=None,
                    help="motifs d'exclusion de l'export public, un par ligne")
    ap.add_argument("--detail", action="store_true",
                    help="lister aussi les liens cassés des fichiers exemptés")
    args = ap.parse_args()
    try:
        c = Controle(args.racine.resolve(), args.surcouche, args.public, args.detail)
        c.lancer()
    except ErreurEntree as e:
        print(f"check_links : entrée illisible : {e}", file=sys.stderr)
        return 2
    if c.surcouche:
        print(f"surcouche : {len(c.surcouche)} fichier(s) contrôlé(s) comme à la racine "
              f"({args.surcouche})")
    if c.public is not None:
        print(f"export public : {len(c.public.motifs)} motif(s) lus dans {args.public}")
    for nom in sorted(c.compte):
        print(f"{nom} : {c.compte[nom]}")
    for raison in sorted(set(c.fichiers_exemptes) | set(c.exemptes)):
        print(f"exemptés ({raison}) : {len(c.fichiers_exemptes[raison])} fichier(s) lus, "
              f"{len(c.exemptes[raison])} lien(s) cassé(s) non bloquant(s)")
        if args.detail:
            for e in c.exemptes[raison]:
                print(f"   exempté : {e}")
    for e in c.echecs:
        print(f"ÉCHEC : {e}")
    if c.echecs:
        print(f"check_links : {len(c.echecs)} lien(s) ou chemin(s) cassé(s)")
        return 1
    print("check_links : tout passe")
    return 0


if __name__ == "__main__":
    sys.exit(main())
