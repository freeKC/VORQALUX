#!/usr/bin/env python3
"""Contrôle de la documentation des SDK (`docs/sdk/`).

Chaque bloc de code d'une page est précédé d'un marqueur qui dit d'où il vient :

    <!-- snippet: CHEMIN#NOM -->                  région entre `// ANCHOR: NOM` et
                                                  `// ANCHOR_END: NOM` (marqueurs exclus)
    <!-- snippet: CHEMIN from="A" to="B" -->      de la première ligne qui contient A à la
                                                  première ligne suivante qui contient B (incluses)
    <!-- snippet: CHEMIN -->                      fichier entier
    <!-- planned -->                              esquisse d'une API À VENIR, dont la première
                                                  ligne dit « PLANNED » ou « À VENIR »

Seuls les blocs `sh`, `toml`, `text`, `json` et `console` peuvent s'en passer (commandes,
réglages, sorties). Les sources admises sont de deux sortes : COMPILÉES (exemples Rust exécutés
par `cargo test --workspace`, programmes C et en-tête de l'interface C) et TEXTES DE RÉFÉRENCE
(documentation d'un composant, recopiée et contrôlée à l'identique, sans être exécutée) ; voir
SOURCES_COMPILEES et TEXTES_DE_REFERENCE. Une page doit dire laquelle des deux elle cite.

Attribut facultatif `pending="BRANCHE"` : le fichier n'existe que sur une branche pas encore
fusionnée. La branche doit exister et ne pas être fusionnée dans HEAD. Sans le fichier dans
l'arbre, l'extrait est lu dans la révision `--ref` si elle est donnée (`git show`, sans rien
écrire), sinon il est compté NOT RUN ; sous `--ref`, une source introuvable est un échec.

Contrôles :

1. extraits identiques à leur source ; sources admises ; régions présentes ;
2. tout bloc de code (y compris `~~~`, blocs à attributs, blocs indentés de quatre espaces) hors
   de la liste blanche porte un marqueur ;
3. parité des langues : mêmes pages en `en/` et `fr/`, mêmes fichiers cités (et mêmes ancres) ;
4. `status.json` : vocabulaire des statuts, résumés dans les deux langues, tableau de statut des
   pages d'entrée engendré depuis lui ;
5. cohérence avec `site/data/targets.json` quand il existe (statut d'ensemble d'une pile, le plus
   avancé des deux sens, égal à celui de l'entrée `sdk` du site) ;
6. liens relatifs : cible suivie par git, hors des fichiers exclus de l'export public (EXCLUS),
   ancre présente parmi les titres de la page visée ;
7. publication : aucune mention d'un fichier exclu de l'export public ni d'un identifiant interne
   de pilotage (lignes de backlog, décisions, étapes de migration) ;
8. écriture : aucun tiret cadratin (U+2014), aucun émoji, aucun mot ou tour de INTERDITS (deux
   langues, hors code), au plus GRAS_MAX passages en gras (`**` ou `__`) par page hors tableaux,
   titres anglais en casse de phrase.

La dernière ligne dit « tout passe » suivi du nombre d'extraits NOT RUN et de l'état du contrôle
du site. `--strict` (employé par `tools/ci.sh`) fait de tout NOT RUN un échec. `--update`
recopie extraits et tableaux depuis leurs sources avant de contrôler. Codes de retour : 0 si tout
passe, 1 sinon, 2 pour une entrée illisible ou une révision `--ref` inconnue. Bibliothèque
standard seulement ; aucune écriture hors de `docs/sdk/` (et seulement avec `--update`).
"""

import argparse
import fnmatch
import json
import re
import subprocess
import sys
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
LANGUES = ("en", "fr")
# Vocabulaire de site/data/targets.json, du plus avancé au moins avancé.
STATUTS = ("available", "beta", "experimental", "in_progress", "planned")
LIBELLES = {
    "en": {"available": "Available", "beta": "Beta", "experimental": "Experimental",
           "in_progress": "In progress", "planned": "Planned"},
    "fr": {"available": "Disponible", "beta": "Bêta", "experimental": "Expérimental",
           "in_progress": "En cours", "planned": "Visé"},
}
ENTETES = {
    "en": ("Stack", "Emission (send)", "Reception (receive)", "Page"),
    "fr": ("Pile", "Émission (envoyer)", "Réception (recevoir)", "Page"),
}
# Blocs admis sans marqueur : commandes, réglages et sorties, jamais du code d'API.
LANGAGES_LIBRES = {"sh", "toml", "text", "json", "console"}
# Chemins du dépôt : lus dans la table unique docs/sdk/paths.json (charger_table), jamais écrits
# ici. Sources admises (compilées, textes de référence), fichiers exclus de l'export public (ni
# lien ni mention), données du site, exemples minimaux, chemins nommés par status.json.
TABLE = {}
SOURCES_COMPILEES = []
TEXTES_DE_REFERENCE = []
EXCLUS = []
RE_IDENTIFIANT_INTERNE = re.compile(r"\b(?:IND|DEC|MIG)-[A-Za-z0-9][\w-]*")
TIRET_CADRATIN = "\u2014"
GRAS_MAX = 4

# Mots et tours qui sonnent comme un prospectus ou un générateur, et promesses juridiques que
# personne n'a vérifiées (consignes du propriétaire du 2026-12-16). Expressions rationnelles,
# insensibles à la casse, appliquées au texte courant (blocs et segments de code retirés) et aux
# résumés de status.json.
INTERDITS = {
    "en": [
        r"\bseamless(ly)?\b", r"\bleverag(e|es|ed|ing)\b", r"\bempower\w*", r"\bpowerful\b",
        r"\brobust(ness)?\b", r"\beffortless(ly)?\b", r"\bdiscover\b", r"\bunlock\w*",
        r"\bwhether you\b", r"\bdive (in|into)\b", r"\bdelve\w*", r"\bharness\w*",
        r"\belevate\w*", r"\bstreamlin\w*", r"\bcutting[- ]edge\b", r"\bstate[- ]of[- ]the[- ]art\b",
        r"\bgame[- ]chang\w*", r"\bblazing(ly)?\b", r"\bbest[- ]in[- ]class\b",
        r"\bin (conclusion|summary)\b", r"\bto sum up\b", r"\bsimply put\b", r"\bnext[- ]level\b",
        r"\bhassle[- ]free\b", r"\brevolutionar\w*", r"\bjourney\b", r"\bworld[- ]class\b",
        r"\bfeel free\b", r"\blet'?s (dive|explore|get started)\b", r"\bbreathtaking\b",
        r"\bsupercharg\w*", r"\bthe power of\b", r"\bin today'?s\b", r"\bcomprehensive\b",
        r"\bnot (just|only|merely)\b", r"\bit is a platform\b",
        r"\bpermission from\b", r"\banyone'?s permission\b", r"\bneeds? our permission\b",
        r"\bno fees?\b", r"\broyalt\w*", r"\bpatent\w*", r"\blicen[cs]e[- ]free\b",
        r"\bnot a product you have to license\b",
        r"\bsecure (transfer|channel|transmission|file)\w*", r"\bauthenticat\w*",
        r"\bno radio waves?\b", r"\bbypass\w*", r"\bget(ting)? around\b",
    ],
    "fr": [
        r"\bdécouvrez\b", r"\bpuissante?s?\b", r"\brobustes?\b", r"\brobustesse\b",
        r"\bsans effort\b", r"\bque vous soyez\b", r"\ben toute simplicité\b",
        r"\bn'hésitez pas\b", r"\ben (conclusion|résumé)\b", r"\bpour résumer\b",
        r"\bde pointe\b", r"\brévolutionnaire\w*", r"\bplongeons\b", r"\bplongez\b",
        r"\bincontournable\w*", r"\bsans couture\b", r"\bexpérience utilisateur fluide\b",
        r"\bboost\w*", r"\bdébloque[rz]?\b", r"\bà portée de main\b", r"\bgrâce à la puissance\b",
        r"\bvéritable\b", r"\bultime\b", r"\bexhaustive?s?\b", r"\bn'a jamais été aussi\b",
        r"\blibérez\b", r"\bpermet(tent)? de facilement\b",
        r"\bpas seulement\b", r"\bnon seulement\b", r"\bc'est une plateforme\b",
        r"\bredevances?\b", r"\bbrevets?\b", r"\baccord de qui que ce soit\b",
        r"\bbesoin de notre accord\b", r"\bsans autorisation\b", r"\bproduit sous licence\b",
        r"\bil serait faux de dire\b",
        r"\btransferts? sécurisés?\b", r"\bcanal sécurisé\b", r"\bauthentifi\w*",
        r"\baucune onde radio\b", r"\bcontourne\w*",
    ],
}
RE_EMOJI = re.compile("[\U0001F000-\U0001FAFF\u2600-\u27BF\u2B00-\u2BFF\uFE0F]")
# Titres anglais : mots qui gardent leur majuscule (noms propres, sigles fréquents).
NOMS_PROPRES = {"Rust", "Android", "Web", "C", "C++", "Kotlin", "Swift", "Windows", "Linux",
                "macOS", "iOS", "iPadOS", "Meta", "Quest", "Python", "VORQALUX", "Apple", ".NET",
                "Dart", "Flutter", "Node", "Chrome", "Safari", "Firefox", "Edge", "Gradle",
                "WebAssembly", "JNI", "Merkle", "I", "SHA-256", "FF1", "P0", "SDK", "SDKs", "API",
                "TxError", "RxError", "Cargo"}

RE_SNIPPET = re.compile(r"<!--\s*snippet:\s*([^\s#]+)(?:#([\w-]+))?((?:\s+[\w-]+=\"[^\"]*\")*)\s*-->")
RE_ATTR = re.compile(r"([\w-]+)=\"([^\"]*)\"")
RE_PLANNED = re.compile(r"<!--\s*planned\s*-->")
# Ouverture : trois accents graves ou tildes au moins, puis la langue et d'éventuels attributs.
RE_FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})\s*([^\s`,{]*)")
RE_LIEN = re.compile(r"\]\(([^)\s]+)\)")
TABLE_DEBUT = "<!-- status-table:begin -->"
TABLE_FIN = "<!-- status-table:end -->"


class ErreurEntree(Exception):
    pass


def docs():
    return RACINE / "docs" / "sdk"


def charger_table():
    """Lit docs/sdk/paths.json et en tire les listes du contrôle."""
    global TABLE
    try:
        TABLE = json.loads(lire(docs() / "paths.json"))
    except json.JSONDecodeError as e:
        raise ErreurEntree(f"docs/sdk/paths.json : JSON illisible ({e})") from e
    for cle in ("repo", "compiled_sources", "reference_texts", "excluded_from_public_export",
                "site_data", "minimal_examples"):
        if cle not in TABLE:
            raise ErreurEntree(f"docs/sdk/paths.json : clé « {cle} » absente")
    SOURCES_COMPILEES[:] = TABLE["compiled_sources"]
    TEXTES_DE_REFERENCE[:] = TABLE["reference_texts"]
    EXCLUS[:] = TABLE["excluded_from_public_export"]


def lire(chemin):
    try:
        return chemin.read_text(encoding="utf-8")
    except OSError as e:
        raise ErreurEntree(f"{chemin} : {e}") from e


def git(*args):
    return subprocess.run(["git", "-C", str(RACINE), *args], capture_output=True)


def exclu(rel):
    # fnmatch : « * » couvre aussi « / », si bien que « docs/product/* » vaut pour tout le dossier.
    return any(fnmatch.fnmatch(rel, m) for m in EXCLUS)


def admise(rel):
    """« compilée », « référence », ou None si la source n'est pas admise."""
    if any(fnmatch.fnmatch(rel, m) for m in SOURCES_COMPILEES):
        return "compilée"
    if rel in TEXTES_DE_REFERENCE:
        return "référence"
    return None


class Sources:
    """Fichiers cités : arbre de travail, sinon révision git `ref` (lecture seule)."""

    def __init__(self, ref):
        self.ref = ref
        self.cache = {}

    def texte(self, rel):
        if rel not in self.cache:
            chemin = RACINE / rel
            if chemin.is_file():
                self.cache[rel] = (lire(chemin), "arbre")
            elif self.ref:
                p = git("show", f"{self.ref}:{rel}")
                self.cache[rel] = ((p.stdout.decode("utf-8"), self.ref) if p.returncode == 0
                                   else (None, None))
            else:
                self.cache[rel] = (None, None)
        return self.cache[rel]


def region(texte, nom=None, debut=None, fin=None):
    """Lignes citées d'un texte source (ancre, bornes de texte, ou fichier entier), ou None."""
    lignes = [l.rstrip("\r") for l in texte.split("\n")]
    if nom:
        d = [i for i, l in enumerate(lignes) if l.strip() == f"// ANCHOR: {nom}"]
        f = [i for i, l in enumerate(lignes) if l.strip() == f"// ANCHOR_END: {nom}"]
        if len(d) != 1 or len(f) != 1 or f[0] <= d[0]:
            return None
        return lignes[d[0] + 1:f[0]]
    if debut is not None or fin is not None:
        if not debut or not fin:
            return None
        d = next((i for i, l in enumerate(lignes) if debut in l), None)
        if d is None:
            return None
        f = next((i for i in range(d, len(lignes)) if fin in lignes[i]), None)
        return None if f is None else lignes[d:f + 1]
    while lignes and not lignes[-1]:
        lignes.pop()
    return lignes


def blocs(lignes):
    """Blocs de code délimités : (ligne d'ouverture, ligne de fermeture, langage)."""
    res, i = [], 0
    while i < len(lignes):
        m = RE_FENCE.match(lignes[i])
        if m:
            clot = m.group(1)
            j = next((j for j in range(i + 1, len(lignes))
                      if re.match(rf"^ {{0,3}}{re.escape(clot[0])}{{{len(clot)},}}\s*$", lignes[j])),
                     None)
            if j is None:
                raise ErreurEntree(f"bloc de code non fermé à la ligne {i + 1}")
            res.append((i, j, m.group(2).lower()))
            i = j + 1
        else:
            i += 1
    return res


def hors_blocs(lignes):
    """Indices des lignes situées hors des blocs délimités."""
    dans = set()
    for o, f, _ in blocs(lignes):
        dans.update(range(o, f + 1))
    return [i for i in range(len(lignes)) if i not in dans]


def marqueur_avant(lignes, i):
    j = i - 1
    while j >= 0 and not lignes[j].strip():
        j -= 1
    return lignes[j] if j >= 0 else ""


def statut_ensemble(pile):
    return STATUTS[min(STATUTS.index(pile[s]["status"]) for s in ("emission", "reception"))]


def echapper(texte):
    """Texte de cellule Markdown : chevrons échappés (un nom d'élément HTML resterait invisible)."""
    return texte.replace("<", "&lt;").replace(">", "&gt;").replace("|", "\\|")


def table_statut(donnees, langue):
    e = ENTETES[langue]
    lignes = [f"| {e[0]} | {e[1]} | {e[2]} | {e[3]} |", "|---|---|---|---|"]
    for p in donnees["stacks"]:
        cellules = [f"{LIBELLES[langue][p[s]['status']]}. {echapper(p[s]['summary'][langue])}"
                    for s in ("emission", "reception")]
        page = f"[{p['doc']}]({p['doc']})" if p.get("doc") else "-"
        lignes.append(f"| {echapper(p['name'][langue])} | {cellules[0]} | {cellules[1]} | {page} |")
    return lignes


def texte_courant(lignes):
    """Texte hors blocs de code, commentaires HTML et segments de code en ligne."""
    t = "\n".join(lignes[i] for i in hors_blocs(lignes))
    t = re.sub(r"<!--.*?-->", " ", t, flags=re.S)
    return re.sub(r"`[^`\n]*`", " ", t)


def ancre(titre):
    """Ancre d'un titre à la manière de GitHub : minuscules, ponctuation retirée, espaces en
    tirets."""
    t = re.sub(r"`", "", titre.strip().lower())
    t = re.sub(r"[^\w\- ]", "", t)
    return t.replace(" ", "-")


def ancres_de(chemin):
    lignes = lire(chemin).split("\n")
    vues, res = {}, set()
    for i in hors_blocs(lignes):
        m = re.match(r"^#{1,6} (.+)$", lignes[i])
        if m:
            a = ancre(m.group(1))
            n = vues.get(a, 0)
            vues[a] = n + 1
            res.add(a if n == 0 else f"{a}-{n}")
    return res


def controler_ecriture(texte, langue, ou, erreurs):
    for motif in INTERDITS[langue]:
        for m in re.finditer(motif, texte, flags=re.I):
            erreurs.append(f"{ou} : tournure interdite « {m.group(0)} »")
    for m in RE_EMOJI.finditer(texte):
        erreurs.append(f"{ou} : émoji ou pictogramme interdit (U+{ord(m.group(0)):04X})")
    if TIRET_CADRATIN in texte:
        erreurs.append(f"{ou} : tiret cadratin (U+2014) interdit")


def controler_publication(texte, ou, erreurs, noms_exclus):
    for m in RE_IDENTIFIANT_INTERNE.finditer(texte):
        erreurs.append(f"{ou} : identifiant interne « {m.group(0)} »")
    for motif in EXCLUS:
        base = motif.rstrip("*")
        if base and base in texte:
            erreurs.append(f"{ou} : mention d'un fichier non publié « {base} »")
    for nom in noms_exclus:
        if nom in texte:
            erreurs.append(f"{ou} : mention d'un fichier non publié « {nom} »")


def controler_titres(lignes, langue, rel, erreurs):
    if langue != "en":
        return
    for i in hors_blocs(lignes):
        l = lignes[i]
        if not re.match(r"^#{1,6} ", l):
            continue
        titre = re.sub(r"`[^`]*`", "", l.lstrip("#").strip())
        mots = re.findall(r"[A-Za-z][\w.+-]*", titre)[1:]
        fautifs = [w for w in mots if w[0].isupper() and w not in NOMS_PROPRES
                   and not w.isupper() and not any(c.isdigit() for c in w)]
        if fautifs:
            erreurs.append(f"{rel}:{i + 1} : titre hors casse de phrase ({', '.join(fautifs)})")


def controler_statut(donnees, erreurs):
    for cle in ("schema", "updated", "stacks"):
        if cle not in donnees:
            erreurs.append(f"status.json : clé « {cle} » absente")
    vus = set()
    for p in donnees.get("stacks", []):
        ident = p.get("id", "?")
        if ident in vus:
            erreurs.append(f"status.json : pile « {ident} » en double")
        vus.add(ident)
        for langue in LANGUES:
            if not p.get("name", {}).get(langue):
                erreurs.append(f"status.json : pile « {ident} » sans nom en « {langue} »")
        for sens in ("emission", "reception"):
            s = p.get(sens)
            if not isinstance(s, dict) or s.get("status") not in STATUTS:
                erreurs.append(f"status.json : « {ident} » {sens} : statut absent ou inconnu")
                continue
            for langue in LANGUES:
                resume = s.get("summary", {}).get(langue)
                if not resume:
                    erreurs.append(f"status.json : « {ident} » {sens} : résumé « {langue} » absent")
                else:
                    controler_ecriture(resume, langue, f"status.json « {ident} » {sens}", erreurs)
        for cle in p.get("paths", []):
            if cle not in TABLE["repo"]:
                erreurs.append(f"status.json : « {ident} » : chemin « {cle} » absent de paths.json")
        if p.get("doc") and not all((docs() / langue / p["doc"]).is_file() for langue in LANGUES):
            erreurs.append(f"status.json : « {ident} » : page {p['doc']} absente en en/ ou fr/")
        for plat in p.get("platforms", []):
            for sens in ("emission", "reception"):
                if plat.get(sens) not in STATUTS:
                    erreurs.append(f"status.json : « {ident} » plateforme « {plat.get('id')} » "
                                   f"{sens} : statut absent ou inconnu")
            for langue in LANGUES:
                note = plat.get("note", {}).get(langue)
                if not note:
                    erreurs.append(f"status.json : « {ident} » plateforme « {plat.get('id')} » : "
                                   f"note « {langue} » absente")
                else:
                    controler_ecriture(note, langue, f"status.json « {ident} »", erreurs)


def controler_site(donnees, chemin_site, erreurs, notes):
    """Rend True si la comparaison a eu lieu, False si le fichier du site est absent."""
    if not chemin_site.is_file():
        notes.append(f"données du site absentes ({chemin_site}) : cohérence avec le site NOT RUN")
        return False
    try:
        site = json.loads(lire(chemin_site))
    except json.JSONDecodeError as e:
        raise ErreurEntree(f"{chemin_site} : JSON illisible ({e})") from e
    sdk = {s["id"]: s for s in site.get("sdk", [])}
    compares = 0
    for p in donnees["stacks"]:
        ident = p.get("site_sdk_id")
        if not ident:
            continue
        if ident not in sdk:
            erreurs.append(f"site : aucune entrée sdk « {ident} » pour la pile « {p['id']} »")
            continue
        compares += 1
        attendu = statut_ensemble(p)
        if sdk[ident].get("status") != attendu:
            erreurs.append(f"site : sdk « {ident} » au statut « {sdk[ident].get('status')} », "
                           f"status.json donne « {attendu} » (le plus avancé des deux sens)")
    for ident in sorted(set(sdk) - {p.get("site_sdk_id") for p in donnees["stacks"]}):
        erreurs.append(f"site : entrée sdk « {ident} » sans pile correspondante dans status.json")
    notes.append(f"données du site : {chemin_site} ({compares} piles comparées)")
    return True


def existe_dans_git(rel, suivis):
    rel = rel.rstrip("/")
    return rel in suivis or any(f.startswith(rel + "/") for f in suivis)


RE_CODE_EN_LIGNE = re.compile(r"`([^`\n]+)`")


def controler_chemins_cites(lignes, rel, ctx):
    """Chaque chemin du dépôt cité en code dans le texte (premier dossier connu de git, sans
    espace ni gabarit) doit exister : un déplacement de dossiers se voit ici."""
    premiers = {f.split("/")[0] for f in ctx.suivis if "/" in f}
    for i in hors_blocs(lignes):
        for m in RE_CODE_EN_LIGNE.finditer(lignes[i]):
            jeton = m.group(1).strip().split("#")[0].split(" § ")[0]
            if not re.fullmatch(r"[\w.\-/]+", jeton) or "/" not in jeton:
                continue
            if jeton.split("/")[0] in premiers and not existe_dans_git(jeton, ctx.suivis):
                ctx.erreurs.append(f"{rel}:{i + 1} : chemin cité absent du dépôt « {jeton} »")


class Contexte:
    def __init__(self, args):
        self.args = args
        self.sources = Sources(args.ref)
        self.erreurs = []
        self.notes = []
        self.not_run = 0
        suivis = git("ls-files", "-z")
        if suivis.returncode != 0:
            raise ErreurEntree(f"{RACINE} : pas un dépôt git lisible")
        self.suivis = set(suivis.stdout.decode("utf-8").split("\0")) - {""}
        self.noms_exclus = sorted({Path(f).name for f in self.suivis if exclu(f)
                                   and Path(f).suffix in (".md", ".csv")} - {"README.md"})
        self.branches = {}

    def branche_en_attente(self, nom):
        """None si la branche convient pour `pending`, sinon la raison du refus."""
        if nom not in self.branches:
            if git("rev-parse", "--verify", "--quiet", f"{nom}^{{commit}}").returncode != 0:
                self.branches[nom] = f"branche « {nom} » introuvable"
            elif git("merge-base", "--is-ancestor", nom, "HEAD").returncode == 0:
                self.branches[nom] = f"branche « {nom} » déjà fusionnée : retirer pending"
            else:
                self.branches[nom] = None
        return self.branches[nom]


def traiter_page(chemin, ctx, donnees, langue):
    args, erreurs = ctx.args, ctx.erreurs
    texte = lire(chemin)
    lignes = texte.split("\n")
    rel = chemin.relative_to(RACINE).as_posix()
    extraits = []
    remplacements = []
    for ouv, ferm, lang in blocs(lignes):
        avant = marqueur_avant(lignes, ouv)
        m = RE_SNIPPET.search(avant)
        if m:
            chemin_src, nom = m.group(1), m.group(2)
            attrs = dict(RE_ATTR.findall(m.group(3) or ""))
            extraits.append(f"{chemin_src}#{nom}" if nom else chemin_src)
            if admise(chemin_src) is None:
                erreurs.append(f"{rel}:{ouv + 1} : source non admise {chemin_src} (ni compilée "
                               "ni texte de référence)")
                continue
            if attrs.get("pending"):
                refus = ctx.branche_en_attente(attrs["pending"])
                if refus:
                    erreurs.append(f"{rel}:{ouv + 1} : pending : {refus}")
                    continue
            src, origine = ctx.sources.texte(chemin_src)
            if src is None:
                if attrs.get("pending") and not args.ref and not args.strict:
                    ctx.not_run += 1
                    ctx.notes.append(f"{rel}:{ouv + 1} : {chemin_src} absent de cet arbre (attend "
                                     f"la fusion de {attrs['pending']}) : extrait NOT RUN")
                else:
                    erreurs.append(f"{rel}:{ouv + 1} : source absente {chemin_src}")
                continue
            if origine != "arbre":
                ctx.notes.append(f"{rel}:{ouv + 1} : {chemin_src} lu dans la révision {origine}")
            attendu = region(src, nom, attrs.get("from"), attrs.get("to"))
            if attendu is None:
                erreurs.append(f"{rel}:{ouv + 1} : région introuvable dans {chemin_src}")
                continue
            if lignes[ouv + 1:ferm] != attendu:
                if args.update:
                    remplacements.append((ouv + 1, ferm, attendu))
                else:
                    erreurs.append(f"{rel}:{ouv + 1} : extrait différent de {chemin_src} "
                                   "(relancer avec --update)")
            if TIRET_CADRATIN in src:
                erreurs.append(f"{chemin_src} : tiret cadratin (U+2014) dans une source citée")
        elif lang not in LANGAGES_LIBRES:
            premiere = lignes[ouv + 1] if ferm > ouv + 1 else ""
            if not RE_PLANNED.search(avant):
                erreurs.append(f"{rel}:{ouv + 1} : bloc « {lang or 'sans langage'} » sans marqueur "
                               "snippet ni planned (code non tiré d'une source contrôlée)")
            elif "PLANNED" not in premiere and "À VENIR" not in premiere:
                erreurs.append(f"{rel}:{ouv + 1} : esquisse à venir dont la première ligne ne "
                               "dit pas PLANNED ou À VENIR")
    for debut, fin, nouvelles in sorted(remplacements, reverse=True):
        lignes[debut:fin] = nouvelles
    if TABLE_DEBUT in lignes or TABLE_FIN in lignes:
        if TABLE_DEBUT not in lignes or TABLE_FIN not in lignes:
            erreurs.append(f"{rel} : marqueurs du tableau de statut incomplets")
        else:
            d, f = lignes.index(TABLE_DEBUT), lignes.index(TABLE_FIN)
            attendu = table_statut(donnees, langue)
            if lignes[d + 1:f] != attendu:
                if args.update:
                    lignes[d + 1:f] = attendu
                else:
                    erreurs.append(f"{rel} : tableau de statut différent de status.json "
                                   "(relancer avec --update)")
    nouveau = "\n".join(lignes)
    if args.update and nouveau != texte:
        chemin.write_text(nouveau, encoding="utf-8", newline="\n")
        print(f"mis à jour : {rel}")
    # Blocs indentés de quatre espaces (code hors marqueur).
    dehors = hors_blocs(lignes)
    for i in dehors:
        precedente = lignes[i - 1] if i > 0 else ""
        if re.match(r"^( {4,}|\t)\S", lignes[i]) and not precedente.strip():
            erreurs.append(f"{rel}:{i + 1} : bloc de code indenté (employer un bloc délimité "
                           "et un marqueur)")
    courant = texte_courant(lignes)
    for m in RE_LIEN.finditer(courant):
        cible = m.group(1)
        if re.match(r"^[a-z]+:", cible):
            continue
        fichier_cible, _, frag = cible.partition("#")
        cible_abs = (chemin.parent / fichier_cible).resolve() if fichier_cible else chemin
        try:
            cible_rel = cible_abs.relative_to(RACINE.resolve()).as_posix()
        except ValueError:
            erreurs.append(f"{rel} : lien « {cible} » hors du dépôt")
            continue
        if cible_rel not in ctx.suivis:
            erreurs.append(f"{rel} : lien « {cible} » : fichier non suivi par git")
        elif exclu(cible_rel):
            erreurs.append(f"{rel} : lien « {cible} » : fichier exclu de l'export public")
        elif frag and cible_rel.endswith(".md") and frag not in ancres_de(cible_abs):
            erreurs.append(f"{rel} : lien « {cible} » : ancre absente de la page visée")
    controler_ecriture(courant, langue, rel, erreurs)
    controler_publication(nouveau, rel, erreurs, ctx.noms_exclus)
    gras = sum(len(re.findall(r"\*\*[^*\n]+\*\*|__[^_\n]+__", l))
               for l in courant.split("\n") if not l.lstrip().startswith("|"))
    if gras > GRAS_MAX:
        erreurs.append(f"{rel} : {gras} passages en gras hors tableaux (au plus {GRAS_MAX})")
    controler_titres(lignes, langue, rel, erreurs)
    controler_chemins_cites(lignes, rel, ctx)
    return sorted(extraits)


def lignes_utiles(texte, nom):
    """(lignes de code, dont hors importations) d'une région : lignes non vides qui ne sont pas
    un commentaire seul ; une importation `use` peut s'étendre sur plusieurs lignes."""
    code, hors_use, dans_use = 0, 0, False
    for ligne in region(texte, nom) or []:
        t = ligne.strip()
        if not t or t.startswith("//"):
            continue
        code += 1
        if t.startswith("use ") or dans_use:
            dans_use = not t.endswith(";")
            continue
        hors_use += 1
    return code, hors_use


def main():
    global RACINE
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
        sys.stderr.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--update", action="store_true",
                    help="réécrire extraits et tableaux depuis leurs sources")
    ap.add_argument("--racine", type=Path, default=RACINE, help="racine du dépôt (essais)")
    ap.add_argument("--site-data", type=Path, default=None,
                    help="fichier de données du site (défaut : site/data/targets.json du dépôt)")
    ap.add_argument("--ref", default=None,
                    help="révision git lue pour un fichier cité absent de l'arbre (lecture seule)")
    ap.add_argument("--strict", "--strict-pending", dest="strict", action="store_true",
                    help="tout extrait NOT RUN et l'absence des données du site sont des échecs")
    args = ap.parse_args()
    RACINE = args.racine.resolve()
    try:
        charger_table()
        site = args.site_data or RACINE / TABLE["site_data"]
        if args.ref and git("rev-parse", "--verify", "--quiet",
                            f"{args.ref}^{{commit}}").returncode != 0:
            raise ErreurEntree(f"révision --ref inconnue : {args.ref}")
        ctx = Contexte(args)
        for cle, chemin in TABLE["repo"].items():
            if not existe_dans_git(chemin, ctx.suivis):
                ctx.erreurs.append(f"docs/sdk/paths.json : « {cle} » : {chemin} absent du dépôt")
        brut = lire(docs() / "status.json")
        try:
            donnees = json.loads(brut)
        except json.JSONDecodeError as e:
            raise ErreurEntree(f"docs/sdk/status.json : JSON illisible ({e})") from e
        if TIRET_CADRATIN in brut:
            ctx.erreurs.append("docs/sdk/status.json : tiret cadratin (U+2014) interdit")
        controler_publication(brut, "docs/sdk/status.json", ctx.erreurs, ctx.noms_exclus)
        controler_statut(donnees, ctx.erreurs)
        pages = {langue: sorted(p.name for p in (docs() / langue).glob("*.md"))
                 for langue in LANGUES}
        if pages["en"] != pages["fr"]:
            ctx.erreurs.append(f"pages différentes : en {pages['en']} ; fr {pages['fr']}")
        extraits = {}
        for langue in LANGUES:
            for nom in pages[langue]:
                extraits[(langue, nom)] = traiter_page(docs() / langue / nom, ctx, donnees, langue)
        for nom in sorted(set(pages["en"]) & set(pages["fr"])):
            if extraits[("en", nom)] != extraits[("fr", nom)]:
                ctx.erreurs.append(f"{nom} : fichiers cités différents entre en/ et fr/")
        for f in sorted(docs().glob("*.md")):
            texte = lire(f)
            if TIRET_CADRATIN in texte:
                ctx.erreurs.append(f"{f.relative_to(RACINE).as_posix()} : tiret cadratin interdit")
        site_compare = controler_site(donnees, site.resolve(), ctx.erreurs, ctx.notes)
        if args.strict and not site_compare:
            ctx.erreurs.append("données du site absentes : interdit en mode strict")
    except ErreurEntree as e:
        print(f"check_sdk_docs : entrée illisible : {e}", file=sys.stderr)
        return 2
    print(f"pages : {sum(len(v) for v in pages.values())} ({', '.join(LANGUES)}) ; "
          f"extraits contrôlés : {sum(len(v) for v in extraits.values())}")
    for nom, s in TABLE["minimal_examples"].items():
        texte, _ = ctx.sources.texte(s)
        if texte is not None and region(texte, nom):
            code, hors_use = lignes_utiles(texte, nom)
            print(f"exemple minimal {s}#{nom} : {code} lignes de code, {hors_use} hors importations")
    for n in sorted(set(ctx.notes)):
        print(f"note : {n}")
    for e in ctx.erreurs:
        print(f"ÉCHEC : {e}")
    reserve = (f"{ctx.not_run} extrait(s) NOT RUN, site "
               f"{'comparé' if site_compare else 'NOT RUN'}")
    if ctx.erreurs:
        print(f"check_sdk_docs : {len(ctx.erreurs)} échec(s) ({reserve})")
        return 1
    print(f"check_sdk_docs : tout passe ({reserve})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
