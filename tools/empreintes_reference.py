#!/usr/bin/env python3
"""Relevé des empreintes de référence avant migration (MIG-0, ligne IND-I1-17 de docs/backlog.csv).

But : prouver, après chaque étape du plan de migration (docs/product/SDK_ARCHITECTURE.md § 17,
MIG-1a à MIG-10), que rien n'a changé dans ce que le logiciel produit. Le script lance les chemins
HORS ÉCRAN existants (aucune fenêtre, aucun GPU, aucun réseau, aucun appareil), normalise leurs
sorties (retrait déclaré des champs d'horloge, de durée, de chemin et de mémoire) et écrit un
relevé JSON stable : pour chaque entrée, son nom, les commandes exactes, les fichiers hachés, leurs
SHA-256 et la liste des champs retirés avant hachage avec leur justification.

Parties (option --parties) :
* emission : états FF1 et FF1-H rendus hors écran par `vorqalux send --profile fast
  --offscreen` (application, binaire nommé vorqalux-tx avant IND-I2-13 ; empreinte SHA-256 de
  chaque image d'état, journal d'émission dont les instants simulés sont ramenés à leur ancre,
  bilan) ; profil P0 : `vorqalux-lab inspect` (outil de recherche, binaire nommé vorqalux avant
  IND-I2-13), trames de `vorqalux-lab export-frames` (octets PNG et pixels décodés), journal par
  présentation de `vorqalux simulate` (paquets, chronologie simulée) ;
* reception : rejeu de la capture réelle F-r3 par `vorqalux-lab fast-decode`, sans et avec
  `--neighbor-eq` (dossier donné par la variable VORQALUX_FR3, sinon NOT RUN) ; avec --labreplay,
  `ff1-labreplay ff1-run` sur F-r3 (sinon NOT RUN) ; transport logique P0 (`vorqalux-lab logical`)
  et FF1 (`vorqalux-lab fast-logical`) ; boucle optique P0 synthétique (`vorqalux-lab sim`, démodulation
  parallèle et séquentielle) ; réception P0 sur images (`vorqalux-lab decode-frames`) ; essai croisé
  synthétique `research/tools/ff1_croise.sh --keep` (émetteur hors écran, caméra synthétique, récepteur
  hors ligne), puis, sur sa capture : décodage à un fil, reprise persistante en deux passes,
  réouverture du magasin archivé avant migration (`magasin_avant/`), rejeu dans la session
  rapide native de vq-ffi (`vq_ffi_fast_replay`) ;
* formats : vecteurs figés suivis par git, ABI JNI (signatures relevées), oracles Python du kit
  (`--check`), oracle R1-S, tests Rust qui confrontent le code aux vecteurs figés ou que le plan
  de migration nomme comme contrôles, instantanés JSON écrits par les tests de vq-ffi ;
* outils : sorties de `tools/check_deps.py` (texte et JSON, avec et sans `cargo tree`) ; entrées
  ÉVOLUTIVES : elles changent par construction au fil de la migration.

Usage (Git Bash, depuis la racine du dépôt, après `source tools/env.sh`) :
    python -I -B -X utf8 tools/empreintes_reference.py --travail DOSSIER [--sortie DOSSIER]
        [--parties emission,reception,formats,outils] [--filtre REGEX] [--arbre-modifie]
        [--sans-construction] [--labreplay] [--garder] [--exporter-magasin DOSSIER]
        [--comparer RELEVE.json] [--invariants-seulement]
    python -I -B -X utf8 tools/empreintes_reference.py --comparer REFERENCE.json --releve AUTRE.json
        [--invariants-seulement]

Variables d'environnement : CARGO_TARGET_DIR (défaut <racine>/target) ; VORQALUX_FR3 (dossier de
l'étape F-r3 d'une séance : sous-dossier `capture/<prise>` au format vqlab-capture-1 et
`tx_log.jsonl` ; donnée mais illisible : ÉCHEC) ; VORQALUX_FR3_SHA256 (SHA-256 attendu du fichier
reconstruit, défaut : celui du fichier de la séance B) ; VORQALUX_FR3_FICHIER (fichier émis, exigé
par --labreplay) ; VORQALUX_BASH (bash de Git, pour research/tools/ff1_croise.sh ; défaut : premier `bash`
du PATH).

Codes de retour : 0 relevé complet sans échec (des parties NOT RUN sont admises et dites) ;
1 une commande a échoué, ou des écarts ont été trouvés par --comparer ; 2 usage, arbre modifié
sans --arbre-modifie, dossier de travail non vide.

Bibliothèque standard seule (Python 3.11). Aucun accès réseau. Aucune écriture dans le dépôt
(contrôlé : l'état `git status` est relevé avant et après, toute différence est un échec), hors
`crates/fast/labreplay/Cargo.lock` créé par la construction de --labreplay et supprimé aussitôt.
"""

import argparse
import csv
import hashlib
import io
import json
import os
import random
import re
import shutil
import struct
import subprocess
import sys
import time
import zlib
from pathlib import Path

FORMAT = "vorqalux-empreintes-1"

# SHA-256 du fichier de 30 Mio émis à l'étape F-r3 de la séance B (research/reports/FF1_seanceB.md,
# research/reports/data/ff1_L8b/identite_hors_ligne.txt).
FR3_SHA256 = "8c12a893f4cfda02486054eefee8f19242f56b150e11f8ffdb4c19bf0fc1955a"

# Codes de retour Windows d'un processus qui n'a pas pu démarrer (manque de mémoire au chargement
# des DLL : STATUS_DLL_INIT_FAILED) ; ce n'est pas un échec de la commande, on la relance.
ECHECS_DE_LANCEMENT = {3221225794, -1073741502}

# ---------------------------------------------------------------------------------------------
# Champs retirés avant hachage, avec leur justification. Un champ JSON est retiré quel que soit
# son niveau d'imbrication ; une colonne CSV est retirée par son nom.

DUREE = "durée de calcul mesurée à l'horloge murale : varie d'une exécution à l'autre"
INSTANT = "instant de l'horloge monotone de la machine (QueryPerformanceCounter) : varie d'une exécution à l'autre"
CHEMIN = "chemin de fichier : dépend du dossier de travail"
DEBIT = "débit de calcul : quotient par une durée murale mesurée"
JOURNAL = "taille d'un journal qui contient des durées écrites en nombre de chiffres variable"

CHAMPS_INSTABLES = {
    "t_ns_ref": INSTANT,
    "t_ready_ns": INSTANT,
    "monotonic_ns": INSTANT,
    "work_ns": DUREE,
    "cpu_time_ns": DUREE,
    "wall_s": DUREE,
    "wall_seconds": DUREE,
    "prepare_seconds": DUREE,
    "elapsed_s": DUREE,
    "instrumentation_cost": DUREE,
    "run_id": "identifiant d'exécution formé du numéro de processus et de l'horloge",
    "precalc_priority_raised": "dépend des droits accordés au processus par le système",
    "transfer_seconds": DUREE,
    "rx_symbols_per_s": DEBIT,
    "tx_symbols_per_s": DEBIT,
    "logical_bytes_per_s": DEBIT,
    "rss_bytes": "mémoire résidente mesurée",
    "peak_rss_bytes": "mémoire résidente mesurée",
    "files": CHEMIN,
    "path": CHEMIN,
    "out": CHEMIN,
    "dir": CHEMIN,
    "work": CHEMIN,
    "ms_per_frame": DUREE,
    "demod_seconds": DUREE,
}

# Suffixes : tout champ (ou colonne) dont le nom finit ainsi est une durée mesurée.
SUFFIXES_INSTABLES = {
    "_ms": DUREE,
    "_wall_s": DUREE,
}

# Instants SIMULÉS des chemins hors écran : l'horloge simulée part d'une ancre lue sur l'horloge
# monotone de la machine, puis avance de façon déterministe (période, tenue, fréquence). Ils sont
# ramenés à leur décalage par rapport à l'ancre du fichier (règles ANCRE_*), ce qui garde la
# chronologie simulée dans le relevé. Dans un fichier sans ancre déclarée, ils restent retirés.
INSTANTS_SIMULES = {"t_acquired_ns", "t_first_ns", "t_last_ns", "t_ns", "first_present_ns", "last_present_ns"}
INSTANT_SANS_ANCRE = INSTANT + " ; aucune ancre déclarée pour ce fichier"

# (sélecteur de l'objet qui porte l'ancre, champ d'ancre, champs ramenés à l'ancre)
ANCRE_FF1 = ({"type": "first_present"}, "t_acquired_ns", ("t_acquired_ns", "t_first_ns", "t_last_ns"))
ANCRE_P0_JOURNAL = ({"event": "start"}, "t_ns_ref", ("t_ns", "first_present_ns", "last_present_ns"))
ANCRE_P0_BILAN = (None, "first_present_ns", ("first_present_ns", "last_present_ns"))


SCHEMA = ("toutes les valeurs : instantanés pris pendant un test qui tourne en temps réel (fenêtres de 5 s, "
          "débits, durées, comptes dépendant de la cadence) ; seule la structure (chemins des clés) est relevée")


# Clés dont la valeur est nulle ou un objet selon le temps RÉEL écoulé pendant le test : la structure
# relevée s'arrête à la clé, sans descendre. Constat du 2026-12-10 (relevé après MIG-6 bis, machine
# ralentie) : dans snapshot_frame_dump.json, les débits de l'entonnoir sont nuls quand moins de 0,5 s
# séparent deux relevés du test et présents sinon ; le binaire de test d'AVANT la modification
# donne le même écart sur la machine ralentie. Les autres instantanés (tests plus longs) portent
# toujours ces objets et gardent leur structure complète.
FEUILLES_SCHEMA = {"snapshot_frame_dump.json": ("funnel_rates.instant", "funnel_rates.average")}


def _schema(obj, prefixe, chemins, feuilles=()):
    """Chemins des clés d'un objet JSON (listes notées [] ; valeurs ignorées ; `feuilles` : chemins
    sous lesquels on ne descend pas)."""
    if isinstance(obj, dict):
        for k, v in obj.items():
            chemin = f"{prefixe}.{k}" if prefixe else k
            chemins.add(chemin)
            if chemin not in feuilles:
                _schema(v, chemin, chemins, feuilles)
    elif isinstance(obj, list):
        for v in obj:
            _schema(v, prefixe + "[]", chemins, feuilles)


def instable(cle, supplementaires):
    if cle in supplementaires:
        return supplementaires[cle]
    if cle in CHAMPS_INSTABLES:
        return CHAMPS_INSTABLES[cle]
    for suffixe, raison in SUFFIXES_INSTABLES.items():
        if cle.endswith(suffixe):
            return raison
    return None


class Echec(Exception):
    """Commande en échec ou sortie absente : l'entrée est marquée ÉCHEC."""


class NonExecute(Exception):
    """Entrée NOT RUN (entrée manquante, dépendance absente) : dite, sans échec."""


# ---------------------------------------------------------------------------------------------
# Outils généraux.


def sha256_octets(b):
    return hashlib.sha256(b).hexdigest()


def sha256_fichier(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while True:
            b = f.read(1 << 22)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


def json_canonique(obj):
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, indent=1) + "\n"


CHAMPS_EMPREINTE = ("statut", "commandes", "fichiers", "valeurs", "champs_retires")


def empreinte_entree(e):
    """SHA-256 d'une entrée du relevé (statut, commandes, fichiers, valeurs, champs retirés)."""
    return sha256_octets(json_canonique({k: e.get(k) for k in CHAMPS_EMPREINTE}).encode("utf-8"))


def ramener(objets, ancre):
    """Ramène les instants simulés à leur décalage par rapport à l'ancre (règle ANCRE_*).

    Rend (objets transformés, valeur de l'ancre) ; (objets, None) si aucun objet ne porte l'ancre
    ni aucun des champs ramenés ; lève Echec si des champs ramenés existent sans ancre."""
    selecteur, champ, champs = ancre
    valeur, present = None, False

    def chercher(o):
        nonlocal valeur, present
        if isinstance(o, dict):
            if any(k in o for k in champs):
                present = True
            if valeur is None and isinstance(o.get(champ), int) and \
                    all(o.get(k) == v for k, v in (selecteur or {}).items()):
                valeur = o[champ]
            for v in o.values():
                chercher(v)
        elif isinstance(o, list):
            for v in o:
                chercher(v)

    for o in objets:
        chercher(o)
    if valeur is None:
        if present:
            raise Echec(f"instants simulés sans ancre {champ}")
        return objets, None

    def appliquer(o):
        if isinstance(o, dict):
            return {k: (v - valeur if k in champs and isinstance(v, int) and not isinstance(v, bool)
                        else appliquer(v)) for k, v in o.items()}
        if isinstance(o, list):
            return [appliquer(v) for v in o]
        return o

    return [appliquer(o) for o in objets], valeur


def ecrire_texte(p, texte):
    Path(p).parent.mkdir(parents=True, exist_ok=True)
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write(texte)


def fichier_source(p, taille, graine):
    """Fichier d'entrée pseudo-aléatoire déterministe (générateur de la bibliothèque standard)."""
    r = random.Random(0xE5_0000 + graine)
    with open(p, "wb") as f:
        reste = taille
        while reste:
            k = min(reste, 1 << 20)
            f.write(r.randbytes(k))
            reste -= k
    return sha256_fichier(p)


def png_pixels(data):
    """Pixels décodés d'un PNG 8 bits non entrelacé (niveaux de gris, RVB, avec ou sans alpha).

    Rend (largeur, hauteur, type de couleur, octets des pixels) ; le hachage des pixels ne dépend
    pas du compresseur."""
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise Echec("PNG : signature absente")
    pos, idat, entete = 8, [], None
    while pos < len(data):
        n, typ = struct.unpack(">I4s", data[pos:pos + 8])
        corps = data[pos + 8:pos + 8 + n]
        pos += 12 + n
        if typ == b"IHDR":
            entete = struct.unpack(">IIBBBBB", corps)
        elif typ == b"IDAT":
            idat.append(corps)
        elif typ == b"IEND":
            break
    if entete is None:
        raise Echec("PNG : en-tête absent")
    w, h, prof, couleur, _, _, entrelace = entete
    if prof != 8 or entrelace != 0 or couleur not in (0, 2, 4, 6):
        raise Echec(f"PNG non pris en charge (profondeur {prof}, couleur {couleur}, entrelacement {entrelace})")
    bpp = {0: 1, 2: 3, 4: 2, 6: 4}[couleur]
    brut = zlib.decompress(b"".join(idat))
    pas = w * bpp
    sortie = bytearray()
    prec = bytearray(pas)
    i = 0
    for _ in range(h):
        filtre = brut[i]
        ligne = bytearray(brut[i + 1:i + 1 + pas])
        i += 1 + pas
        if filtre == 1:
            for x in range(bpp, pas):
                ligne[x] = (ligne[x] + ligne[x - bpp]) & 255
        elif filtre == 2:
            for x in range(pas):
                ligne[x] = (ligne[x] + prec[x]) & 255
        elif filtre == 3:
            for x in range(pas):
                a = ligne[x - bpp] if x >= bpp else 0
                ligne[x] = (ligne[x] + ((a + prec[x]) >> 1)) & 255
        elif filtre == 4:
            for x in range(pas):
                a = ligne[x - bpp] if x >= bpp else 0
                b = prec[x]
                c = prec[x - bpp] if x >= bpp else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                ligne[x] = (ligne[x] + pr) & 255
        elif filtre != 0:
            raise Echec(f"PNG : filtre {filtre} inconnu")
        sortie += ligne
        prec = ligne
    return w, h, couleur, bytes(sortie)


# ---------------------------------------------------------------------------------------------
# Relevé.


class Releve:
    def __init__(self, args, racine):
        self.args = args
        self.racine = racine
        self.travail = Path(args.travail).resolve()
        cible = os.environ.get("CARGO_TARGET_DIR") or str(racine / "target")
        self.cible = Path(cible).resolve()
        self.release = self.cible / "release"
        self.exe = ".exe" if os.name == "nt" else ""
        self.fr3 = os.environ.get("VORQALUX_FR3")
        self.marqueurs = {}
        # Programmes désignés par leur nom dans les commandes relevées (leur chemin dépend de la machine).
        self.bash = os.environ.get("VORQALUX_BASH") or shutil.which("bash")
        self.noms_programmes = {sys.executable: "python", self.bash: "bash"}
        for chemin, marque in ((self.travail, "<travail>"), (self.cible, "<cible>"),
                               (self.racine, "<racine>")):
            self.ajouter_marqueur(chemin, marque)
        if self.fr3:
            self.ajouter_marqueur(Path(self.fr3).resolve(), "<fr3>")
        self.journal = []
        self.cache = {}
        self.entrees = []
        self.echecs = 0

    def ajouter_marqueur(self, chemin, marque):
        """Remplace partout ce chemin (toutes ses graphies : séparateurs, casse, forme /d/… de Git
        Bash, chemin résolu) par un marqueur."""
        formes = set()
        for base in {os.path.abspath(str(chemin)), str(Path(chemin).resolve())}:
            formes |= {base.replace("/", "\\"), base.replace("\\", "/")}
            if len(base) > 1 and base[1] == ":":
                formes.add(f"/{base[0]}{base[2:]}".replace("\\", "/"))
        for f in formes:
            self.marqueurs[f.lower()] = marque
        motifs = sorted(self.marqueurs, key=len, reverse=True)
        self.motif = re.compile("|".join(re.escape(m) for m in motifs), re.IGNORECASE)

    def masquer(self, texte):
        if not self.marqueurs:
            return texte
        return self.motif.sub(lambda m: self.marqueurs[m.group(0).lower()], texte)

    def bin(self, nom):
        return str(self.release / f"{nom}{self.exe}")

    def exemple(self, nom):
        return str(self.release / "examples" / f"{nom}{self.exe}")

    # -- exécution ----------------------------------------------------------------------------

    def afficher_programme(self, prog):
        """Nom d'un programme dans les commandes relevées : `python`, `bash`, ou, pour un binaire
        de la cible, `<cible>/release/<nom>` sans suffixe (même graphie sur toute plateforme)."""
        prog = str(prog)
        if prog in self.noms_programmes:
            return self.noms_programmes[prog]
        try:
            rel = Path(prog).resolve().relative_to(self.cible)
            nom = rel.as_posix()
            if self.exe and nom.endswith(self.exe):
                nom = nom[:-len(self.exe)]
            return f"<cible>/{nom}"
        except ValueError:
            m = self.afficher_argument(prog)
            if self.exe and m.startswith("<") and m.endswith(self.exe):
                m = m[:-len(self.exe)]
            return m

    def afficher_argument(self, c):
        """Argument masqué ; un chemin de la machine devenu marqueur s'écrit avec des barres obliques."""
        m = self.masquer(str(c))
        if re.match(r"<\w+>", m):
            m = m.replace("\\", "/")
        return m

    def lancer(self, cmd, cwd, sortie=None, erreurs=None, env=None, codes_admis=(0,)):
        """Lance cmd (liste) dans cwd ; stdout vers `sortie`, stderr vers `erreurs` (fichiers) ou
        capturés. Relance une fois un processus qui n'a pas pu démarrer. Rend (code, stdout,
        stderr) ; lève Echec si le code n'est pas admis."""
        affichage = [self.afficher_programme(cmd[0])] + [self.afficher_argument(c) for c in cmd[1:]]
        texte_cmd = " ".join(_citer(c) for c in affichage)
        environnement = dict(os.environ)
        environnement["PYTHONIOENCODING"] = "utf-8"
        if env:
            environnement.update(env)
        for essai in (1, 2):
            t0 = time.monotonic()
            fo = open(sortie, "wb") if sortie else subprocess.PIPE
            fe = open(erreurs, "wb") if erreurs else subprocess.PIPE
            try:
                p = subprocess.run(cmd, cwd=cwd, stdout=fo, stderr=fe, env=environnement,
                                   stdin=subprocess.DEVNULL)
            finally:
                if sortie:
                    fo.close()
                if erreurs:
                    fe.close()
            duree = time.monotonic() - t0
            out = p.stdout if not sortie else Path(sortie).read_bytes()
            err = p.stderr if not erreurs else Path(erreurs).read_bytes()
            self.journal.append({"commande": texte_cmd, "dossier": self.masquer(str(cwd)),
                                 "code": p.returncode, "duree_s": round(duree, 3), "essai": essai})
            print(f"  [{p.returncode}] {duree:7.1f} s  {texte_cmd[:150]}", flush=True)
            lancement = (p.returncode in ECHECS_DE_LANCEMENT
                         or b"STATUS_DLL_INIT_FAILED" in (out or b"") + (err or b""))
            if lancement and essai == 1:
                print("  échec de lancement (STATUS_DLL_INIT_FAILED) : relance", flush=True)
                time.sleep(5)
                continue
            break
        if p.returncode not in codes_admis:
            fin = (err or b"")[-1500:].decode("utf-8", "replace")
            raise Echec(f"code de retour {p.returncode} : {texte_cmd}\n{self.masquer(fin)}")
        return p.returncode, out or b"", err or b""

    # -- normalisation et hachage --------------------------------------------------------------

    def _retirer(self, obj, supp, retires, ramenes=()):
        if isinstance(obj, dict):
            res = {}
            for k, v in obj.items():
                raison = instable(k, supp)
                if raison is None and k in INSTANTS_SIMULES and k not in ramenes:
                    raison = INSTANT_SANS_ANCRE
                if raison is not None:
                    retires[k] = raison
                    continue
                res[k] = self._retirer(v, supp, retires, ramenes)
            return res
        if isinstance(obj, list):
            return [self._retirer(v, supp, retires, ramenes) for v in obj]
        if isinstance(obj, str):
            return self.masquer(obj)
        return obj

    def fichier(self, entree, chemin, nom, mode="brut", supp=None, substitutions=None,
                lignes_retirees=None, role="sortie", ancre=None, feuilles=None):
        """Hache un fichier après normalisation et l'inscrit dans l'entrée.

        modes : brut (octets tels quels), json, jsonl, csv (colonnes retirées par nom),
        texte (chemins masqués, substitutions et lignes retirées déclarées) ; `ancre` (json,
        jsonl) : règle ANCRE_* qui ramène les instants simulés à leur décalage."""
        supp = supp or {}
        chemin = Path(chemin)
        if not chemin.is_file():
            raise Echec(f"sortie absente : {self.masquer(str(chemin))}")
        retires = {}
        normalisation = []

        def ancrer(objets):
            if not ancre:
                return objets, ()
            objets, valeur = ramener(objets, ancre)
            if valeur is None:
                return objets, ()
            selecteur, champ, champs = ancre
            ou = f" de l'objet {json.dumps(selecteur, ensure_ascii=False)}" if selecteur else ""
            normalisation.append(f"instants simulés ramenés à l'ancre ({champ}{ou}) : {', '.join(champs)}")
            return objets, champs

        if mode == "brut":
            st = chemin.stat()
            cle = (str(chemin.resolve()), st.st_size, st.st_mtime_ns)
            if cle not in self.cache:
                self.cache[cle] = sha256_fichier(chemin)
            empreinte = self.cache[cle]
            taille = st.st_size
            contenu = None
        else:
            texte = chemin.read_bytes().decode("utf-8")
            if mode == "json":
                normalisation.append("JSON relu et réécrit trié")
                (obj,), ramenes = ancrer([json.loads(texte)])
                contenu = json_canonique(self._retirer(obj, supp, retires, ramenes))
            elif mode == "jsonl":
                normalisation.append("JSONL relu ligne à ligne et réécrit trié")
                objets, ramenes = ancrer([json.loads(l) for l in texte.splitlines() if l.strip()])
                lignes = [json.dumps(self._retirer(o, supp, retires, ramenes), ensure_ascii=False, sort_keys=True)
                          for o in objets]
                contenu = "\n".join(lignes) + "\n"
            elif mode == "csv":
                lecteur = list(csv.reader(io.StringIO(texte)))
                if not lecteur:
                    contenu = ""
                else:
                    entete = lecteur[0]
                    garder = []
                    for i, c in enumerate(entete):
                        raison = instable(c, supp)
                        if raison is None:
                            garder.append(i)
                        else:
                            retires[c] = raison
                    tampon = io.StringIO()
                    w = csv.writer(tampon, lineterminator="\n")
                    for ligne in lecteur:
                        w.writerow([self.masquer(ligne[i]) if i < len(ligne) else "" for i in garder])
                    contenu = tampon.getvalue()
                normalisation.append("CSV relu, colonnes instables retirées")
            elif mode in ("schema", "schema-jsonl"):
                objets = [json.loads(l) for l in texte.splitlines() if l.strip()] if mode == "schema-jsonl" \
                    else [json.loads(texte)]
                chemins = set()
                for obj in objets:
                    _schema(obj, "", chemins, feuilles or ())
                contenu = "".join(c + "\n" for c in sorted(chemins))
                retires["(valeurs)"] = supp.get("(valeurs)", SCHEMA)
                normalisation.append("structure seule : chemins des clés triés, valeurs retirées")
                if feuilles:
                    normalisation.append("clés non descendues (nulles ou objets selon le temps réel écoulé) : "
                                         + ", ".join(feuilles))
            elif mode == "texte":
                lignes = []
                for ligne in texte.replace("\r\n", "\n").split("\n"):
                    if lignes_retirees and any(re.search(m, ligne) for m in lignes_retirees):
                        continue
                    for motif, rempl in (substitutions or []):
                        ligne = re.sub(motif, rempl, ligne)
                    lignes.append(self.masquer(ligne))
                contenu = "\n".join(lignes)
                normalisation.append("texte, fins de ligne LF")
                if lignes_retirees:
                    normalisation.append("lignes retirées : " + " ; ".join(lignes_retirees))
                if substitutions:
                    normalisation.append("substitutions : " + " ; ".join(f"{m} -> {r}" for m, r in substitutions))
            else:
                raise ValueError(mode)
            octets = contenu.encode("utf-8")
            empreinte = sha256_octets(octets)
            taille = len(octets)
            if "<travail>" in contenu or "<racine>" in contenu or "<cible>" in contenu or "<fr3>" in contenu:
                normalisation.append("chemins de la machine remplacés par des marqueurs")
            # Copie normalisée conservée dans le dossier de travail (diagnostic d'un écart).
            ecrire_texte(self.travail / "normalise" / _nom_fichier(entree["nom"]) / nom.replace("/", "__"),
                         contenu)
        entree["fichiers"].append({"nom": nom, "role": role, "sha256": empreinte, "octets": taille,
                                   "normalisation": " ; ".join(normalisation) or "aucune"})
        for champ, raison in retires.items():
            entree["_retires"][champ] = raison
        return empreinte

    # -- entrées ---------------------------------------------------------------------------------

    def nouvelle(self, nom, partie, nature, description, invariant=True):
        return {"nom": nom, "partie": partie, "nature": nature, "description": description,
                "invariant": invariant, "statut": "OK", "commandes": [], "fichiers": [],
                "valeurs": {}, "_retires": {}}

    def dossier(self, nom):
        return self.travail / "runs" / _nom_fichier(nom)

    def executer(self, entree, fonction, purger=True):
        """Exécute une entrée ; rend son statut (None si --filtre l'écarte). `purger=False` :
        les fichiers de plus de 8 Mio restent, pour des entrées qui en dépendent (purge
        ensuite par `purger`)."""
        if self.args.filtre and not re.search(self.args.filtre, entree["nom"]):
            return None
        print(f"- {entree['nom']}", flush=True)
        dossier = self.dossier(entree["nom"])
        dossier.mkdir(parents=True, exist_ok=True)
        n_journal = len(self.journal)
        try:
            fonction(entree, dossier)
        except NonExecute as e:
            entree["statut"] = "NOT RUN"
            entree["raison"] = self.masquer(str(e))
            entree["fichiers"] = []
            entree["valeurs"] = {}
            entree["_retires"] = {}
            print(f"  NOT RUN : {entree['raison']}", flush=True)
        except Echec as e:
            entree["statut"] = "ECHEC"
            entree["raison"] = self.masquer(str(e))
            self.echecs += 1
            print(f"  ÉCHEC : {entree['raison']}", flush=True)
        entree["commandes"] = [j["commande"] for j in self.journal[n_journal:] if j["essai"] == 1] \
            or entree["commandes"]
        entree["champs_retires"] = [{"champ": k, "justification": v}
                                    for k, v in sorted(entree.pop("_retires").items())]
        entree["sha256"] = empreinte_entree(entree)
        self.entrees.append(entree)
        if purger:
            self.purger(dossier)
        return entree["statut"]

    def purger(self, dossier):
        if self.args.garder or not dossier.is_dir():
            return
        for gros in dossier.rglob("*"):
            if gros.is_file() and gros.stat().st_size > (8 << 20):
                gros.unlink()


def _citer(c):
    c = str(c)
    return c if re.fullmatch(r"[\w@%+=:,./\\<>-]+", c) else "'" + c.replace("'", "'\\''") + "'"


def _nom_fichier(nom):
    return re.sub(r"[^\w.-]+", "_", nom)


def lire_json(p):
    return json.loads(Path(p).read_text(encoding="utf-8"))


def prendre(obj, *chemins):
    """Valeurs choisies d'un objet JSON (chemins pointés) pour la lecture humaine du relevé."""
    res = {}
    for c in chemins:
        v = obj
        for morceau in c.split("."):
            if isinstance(v, dict) and morceau in v:
                v = v[morceau]
            else:
                v = None
                break
        res[c] = v
    return res


# ---------------------------------------------------------------------------------------------
# Partie ÉMISSION.

PETIT = ["--screen", "1280x800", "--module", "8"]
PLEINE = ["--screen", "3200x2000", "--module", "20"]
COMPTEUR = "4294967270"  # proche du rebouclage sur 32 bits, comme research/tools/ff1_croise.sh

# (nom, réglages de l'émetteur, taille du fichier, graine, nombre d'états)
CONFIGS_FF1 = [
    ("petit-c0-t8", ["--code", "0", "--hold", "8"] + PETIT, 307200, 1, 40),
    ("petit-c1-t8-verify", ["--code", "1", "--hold", "8", "--verify"] + PETIT, 307200, 2, 40),
    ("petit-c2-t6", ["--code", "2", "--hold", "6"] + PETIT, 307200, 3, 40),
    ("petit-c3-t6", ["--code", "3", "--hold", "6"] + PETIT, 307200, 4, 40),
    ("petit-c3-t8-passe-unique", ["--code", "3", "--hold", "8", "--single-pass"] + PETIT, 65536, 5, 400),
    ("petit-c4-t6-experimental", ["--code", "4", "--hold", "6", "--experimental-codes"] + PETIT, 307200, 6, 40),
    ("pleine-c3-t6", ["--code", "3", "--hold", "6"] + PLEINE, 1048576, 7, 24),
    # Programmes du registre de la séance G (research/tools/ff1h_croise.sh, ADR 0013 révision après C0).
    ("G-A-t6", ["--program", "c2:3x10,c2:0x6", "--hold", "6"] + PLEINE, 12582912, 8, 48),
    ("G-A-t8", ["--program", "c2:3x10,c2:0x6", "--hold", "8"] + PLEINE, 12582912, 8, 48),
    ("G-C-t6", ["--program", "c2:3x4,c2:2x3,c4:3x4,c8:0x5", "--hold", "6"] + PLEINE, 524288, 9, 48),
    ("G-C-t8", ["--program", "c2:3x4,c2:2x3,c4:3x4,c8:0x5", "--hold", "8"] + PLEINE, 524288, 9, 48),
    # Identifiants gelés (ADR 0014) : codes expérimentaux 5 et 6, cellules 3 et 12 en session à
    # type unique, programme à cellules 3, 6 et 12, rattrapage ρ et fenêtres multiples.
    ("petit-c5-t8-experimental", ["--code", "5", "--hold", "8", "--experimental-codes"] + PETIT, 307200, 10, 40),
    ("petit-c6-t6-experimental", ["--code", "6", "--hold", "6", "--experimental-codes"] + PETIT, 307200, 11, 40),
    ("petit-cell3", ["--code", "1", "--cell", "3"] + PETIT, 307200, 12, 40),
    ("pleine-cell12", ["--code", "1", "--cell", "12"] + PLEINE, 1048576, 13, 24),
    ("pleine-prog-c3-c6-c12", ["--program", "c3:1x8,c6:3x8,c12:3x16"] + PLEINE, 1048576, 14, 64),
    ("petit-rho-fenetres", ["--code", "1", "--rho", "0.25", "--window", "1"] + PETIT, 307200, 15, 40),
]

TEXTE_DUREES = [
    (r"calcul [0-9]+[,.][0-9]+ s", "calcul <durée>"),
    # Durée réelle de la vérification de --verify (0,1 s ou 0,2 s selon la charge : constat du
    # 2026-12-10, deux relevés du même arbre).
    (r"(états différents du rendu unique) ; [0-9]+[,.][0-9]+ s", r"\1 ; <durée>"),
    (r"([0-9]+ lignes), [0-9]+ o,", r"\1, <octets> o,"),
]
SUPP_JOURNAL = {"bytes_written": JOURNAL}
LIGNES_DUREES = [r"ms \(machine chargée\)", r"^\s*préparation d'un état", r"vérification .* en [0-9]"]


def entree_ff1(rel, nom, reglages, taille, graine, etats):
    def faire(e, d):
        src = d / "source.bin"
        sha = fichier_source(src, taille, graine)
        e["valeurs"]["source"] = {"octets": taille, "graine": graine, "sha256": sha}
        cmd = [rel.bin("vorqalux"), "send", "source.bin", "--profile", "fast"] + reglages + [
            "--offscreen", "tx", "--store", "hashes", "--states", str(etats), "--render-threads", "4",
            "--initial-counter", COMPTEUR, "--txlog", "txlog.jsonl", "--report", "bilan.json"]
        rel.lancer(cmd, d, sortie=d / "console.txt", erreurs=d / "console_erreurs.txt")
        rel.fichier(e, d / "tx" / "states.jsonl", "tx/states.jsonl", "jsonl")
        rel.fichier(e, d / "tx" / "summary.json", "tx/summary.json", "json", supp=SUPP_JOURNAL)
        rel.fichier(e, d / "bilan.json", "bilan.json", "json", supp=SUPP_JOURNAL)
        rel.fichier(e, d / "txlog.jsonl", "txlog.jsonl", "jsonl", ancre=ANCRE_FF1)
        rel.fichier(e, d / "console.txt", "console.txt", "texte", substitutions=TEXTE_DUREES,
                    lignes_retirees=LIGNES_DUREES)
        s = lire_json(d / "tx" / "summary.json")
        e["valeurs"].update(prendre(s, "stream_sha256", "states_indexed", "end_reason",
                                    "emission.manifest_id", "verify.bytes_differing",
                                    "verify.sha256_mismatches"))
        e["valeurs"]["sha256_etats"] = sha256_octets("".join(
            json.loads(l)["sha256"] + "\n" for l in (d / "tx" / "states.jsonl").read_text(
                encoding="utf-8").splitlines() if l.strip()).encode())
    e = rel.nouvelle(f"emission/ff1/{nom}", "emission", "SIMULATION",
                     "émetteur réel, chemin hors écran (horloge simulée, non cadencé) : SHA-256 de "
                     "l'image luma de chaque état rendu (states.jsonl), bilan, journal d'émission")
    rel.executer(e, faire)


def entree_p0_inspect(rel):
    def faire(e, d):
        sha = fichier_source(d / "source.bin", 300000, 20)
        e["valeurs"]["source"] = {"octets": 300000, "graine": 20, "sha256": sha}
        rel.lancer([rel.bin("vorqalux-lab"), "inspect", "source.bin", "--json"], d, sortie=d / "inspect.json")
        rel.fichier(e, d / "inspect.json", "inspect.json", "json")
        e["valeurs"].update(prendre(lire_json(d / "inspect.json"), "manifest_id", "merkle_root", "tag"))
    rel.executer(rel.nouvelle("emission/p0/inspect", "emission", "CALCUL",
                              "manifeste P0 d'un fichier : manifest_id, racine de Merkle, étiquette"), faire)


def entree_p0_trames(rel, ordo):
    def faire(e, d):
        sha = fichier_source(d / "source.bin", 300000, 20)
        e["valeurs"]["source"] = {"octets": 300000, "graine": 20, "sha256": sha}
        rel.lancer([rel.bin("vorqalux-lab"), "export-frames", "source.bin", "--out", "trames", "--count", "36",
                    "--scale", "1", "--schedule", ordo, "--json"], d, sortie=d / "export.json")
        rel.fichier(e, d / "export.json", "export.json", "json")
        rel.fichier(e, d / "trames" / "frames.json", "trames/frames.json", "json")
        lignes = []
        for png in sorted((d / "trames").glob("*.png")):
            data = png.read_bytes()
            w, h, couleur, pixels = png_pixels(data)
            lignes.append(f"{png.name} {w}x{h} couleur {couleur} png {sha256_octets(data)} "
                          f"pixels {sha256_octets(pixels)}\n")
        if not lignes:
            raise Echec("aucune trame PNG écrite")
        ecrire_texte(d / "trames.txt", "".join(lignes))
        rel.fichier(e, d / "trames.txt", "trames.txt (empreintes des PNG et de leurs pixels décodés)", "texte")
        e["valeurs"]["trames"] = len(lignes)
        e["valeurs"]["sha256_pixels"] = sha256_octets("".join(l.split(" pixels ")[1] for l in lignes).encode())
    rel.executer(rel.nouvelle(f"emission/p0/trames-{ordo.replace(':', '')}", "emission", "CALCUL",
                              f"36 présentations P0 exportées en PNG (ordonnancement {ordo}, échelle 1) : "
                              "octets PNG et pixels décodés"), faire)


def entree_p0_simulation(rel, ordo):
    def faire(e, d):
        sha = fichier_source(d / "source.bin", 300000, 20)
        e["valeurs"]["source"] = {"octets": 300000, "graine": 20, "sha256": sha}
        rel.lancer([rel.bin("vorqalux"), "simulate", "source.bin", "--schedule", ordo, "--seconds", "2",
                    "--report", "bilan.json", "--txlog", "journal.jsonl"], d,
                   sortie=d / "console.txt", erreurs=d / "console_erreurs.txt")
        rel.fichier(e, d / "journal.jsonl", "journal.jsonl", "jsonl", ancre=ANCRE_P0_JOURNAL)
        rel.fichier(e, d / "bilan.json", "bilan.json", "json", supp=SUPP_JOURNAL, ancre=ANCRE_P0_BILAN)
    rel.executer(rel.nouvelle(f"emission/p0/simulation-{ordo.replace(':', '')}", "emission", "SIMULATION",
                              f"diffuseur P0 sans écran (vorqalux simulate, {ordo}, 2 s simulées) : "
                              "composition en paquets de chaque présentation (journal), bilan"), faire)


def partie_emission(rel):
    for nom, reglages, taille, graine, etats in CONFIGS_FF1:
        entree_ff1(rel, nom, reglages, taille, graine, etats)
    entree_p0_inspect(rel)
    for ordo in ("p0", "joint:64"):
        entree_p0_trames(rel, ordo)
    for ordo in ("p0", "joint:64"):
        entree_p0_simulation(rel, ordo)


# ---------------------------------------------------------------------------------------------
# Partie RÉCEPTION.

# Lignes de summary.txt faites de durées murales et de mémoire mesurée (leurs valeurs stables sont
# aussi dans summary.json, qui est haché).
FAST_DECODE_TEXTE = [r"front par étape \(moyennes, ms\)", r"^mémoire : pic résident du processus",
                     r"^calcul \(ce PC"]
SUPP_FAST_DECODE = {"timing": "débits de calcul mesurés à l'horloge murale (images par seconde, états LDPC "
                              "par seconde) ; le nombre de fils est fixé par la commande"}


def fichiers_fast_decode(rel, e, d, dossier, prefixe, cle=None):
    """Rapport de fast-decode (dossier --out) ; valeurs lisibles dans e["valeurs"] (ou sous `cle`)."""
    rap = dossier / "rapport"
    rel.fichier(e, rap / "codes.csv", f"{prefixe}rapport/codes.csv", "brut")
    for nom in ("etats.csv", "images.csv", "progression.csv", "types.csv"):
        if (rap / nom).exists():
            rel.fichier(e, rap / nom, f"{prefixe}rapport/{nom}", "csv")
    rel.fichier(e, rap / "summary.json", f"{prefixe}rapport/summary.json", "json", supp=SUPP_FAST_DECODE)
    if (dossier / "reprise.json").exists():
        rel.fichier(e, dossier / "reprise.json", f"{prefixe}reprise.json", "json")
    s = lire_json(rap / "summary.json")
    cible = e["valeurs"] if cle is None else e["valeurs"].setdefault(cle, {})
    cible.update(prendre(s, "status", "sha256_out", "frames", "frames_locked", "states_decoded",
                         "blocks_decoded", "blocks_shown"))
    cible["codes.csv"] = sha256_fichier(rap / "codes.csv")


def prise_fr3(rel):
    """Dossier de l'étape F-r3 et sa prise unique. NOT RUN si VORQALUX_FR3 est absente ;
    ÉCHEC si elle est donnée mais ne désigne pas une étape lisible (faute de l'opérateur)."""
    if not rel.fr3:
        raise NonExecute("variable VORQALUX_FR3 absente : capture réelle F-r3 non fournie")
    etape = Path(rel.fr3)
    if not (etape / "capture").is_dir():
        raise Echec(f"VORQALUX_FR3 donnée mais sans sous-dossier capture/ : {etape}")
    prises = sorted(p for p in (etape / "capture").glob("*") if p.is_dir())
    if len(prises) != 1:
        raise Echec(f"VORQALUX_FR3 : un seul sous-dossier attendu dans capture/ ({len(prises)} trouvés)")
    rel.ajouter_marqueur(prises[0].resolve(), "<capture>")
    return etape, prises[0]


def entree_fr3(rel, egaliseur):
    def faire(e, d):
        _, cap = prise_fr3(rel)
        for nom in ("meta.json", "frames.jsonl", "luma.raw"):
            rel.fichier(e, cap / nom, f"capture/{nom}", "brut", role="entrée")
        attendu = os.environ.get("VORQALUX_FR3_SHA256", FR3_SHA256)
        cmd = [rel.bin("vorqalux-lab"), "fast-decode", "--capture", str(cap), "--out", "dec",
               "--expect-sha256", attendu, "--threads", "4", "--progress-every", "0"]
        if egaliseur:
            cmd.append("--neighbor-eq")
        rel.lancer(cmd, d, sortie=d / "console.txt", erreurs=d / "console_erreurs.txt")
        fichiers_fast_decode(rel, e, d, d / "dec", "dec/")
        rel.fichier(e, d / "dec" / "rapport" / "summary.txt", "dec/rapport/summary.txt", "texte",
                    lignes_retirees=FAST_DECODE_TEXTE)
        if not rel.args.garder:
            shutil.rmtree(d / "dec" / "store", ignore_errors=True)
    nom = "egaliseur" if egaliseur else "sans-egaliseur"
    rel.executer(rel.nouvelle(f"reception/fr3/fast-decode-{nom}", "reception", "REJEU",
                              "rejeu hors ligne de la capture réelle F-r3 (séance B, 932 images 4K) par "
                              f"vorqalux-lab fast-decode {'avec' if egaliseur else 'sans'} --neighbor-eq"), faire)


def entree_fr3_labreplay(rel, egaliseur):
    def faire(e, d):
        if not rel.args.labreplay:
            raise NonExecute("option --labreplay absente : rejeu de laboratoire ff1-run non demandé")
        etape, cap = prise_fr3(rel)
        fichier = os.environ.get("VORQALUX_FR3_FICHIER")
        if not fichier or not Path(fichier).is_file():
            raise Echec("--labreplay demandé, mais VORQALUX_FR3_FICHIER absente ou ne désigne pas un fichier")
        rel.ajouter_marqueur(Path(fichier).resolve(), "<fichier_fr3>")
        source_fd = rel.dossier(
            f"reception/fr3/fast-decode-{'egaliseur' if egaliseur else 'sans-egaliseur'}") / "dec" / "rapport"
        if not (source_fd / "summary.json").exists():
            raise Echec("rapport fast-decode de F-r3 absent (entrée fast-decode non exécutée)")
        if not rel.labreplay or not Path(rel.labreplay).is_file():
            raise Echec("binaire ff1-labreplay absent")
        rel.fichier(e, fichier, "fichier émis", "brut", role="entrée")
        rel.fichier(e, etape / "tx_log.jsonl", "tx_log.jsonl", "brut", role="entrée")
        cmd = [rel.labreplay, "ff1-run", "--capture", str(cap), "--file", fichier, "--txlog",
               str(etape / "tx_log.jsonl"), "--out", "run", "--codes", "affiche", "--fast-decode", str(source_fd)]
        if egaliseur:
            cmd.append("--neighbor-eq")
        rel.lancer(cmd, d, sortie=d / "console.txt", erreurs=d / "console_erreurs.txt",
                   env={"RAYON_NUM_THREADS": "4"})
        run = d / "run"
        for p in sorted(run.rglob("*")):
            if not p.is_file():
                continue
            nom = p.relative_to(run).as_posix()
            if p.suffix == ".csv":
                rel.fichier(e, p, f"run/{nom}", "csv")
            elif p.suffix == ".json":
                rel.fichier(e, p, f"run/{nom}", "json")
            elif p.name == "summary.txt":
                rel.fichier(e, p, f"run/{nom}", "texte",
                            lignes_retirees=[r"^coûts :", r"^durée totale"],
                            substitutions=[(r"régénérés en [0-9]+[.,][0-9]+ s", "régénérés en <durée>")])
        e["valeurs"].update(prendre(lire_json(run / "verdict.json"), "exit_code", "agreement"))
    nom = "egaliseur" if egaliseur else "sans-egaliseur"
    rel.executer(rel.nouvelle(f"reception/fr3/ff1-run-{nom}", "reception", "REJEU",
                              "rejeu de laboratoire ff1-labreplay ff1-run sur F-r3 (états régénérés, GMI, "
                              f"recoupement) {'avec' if egaliseur else 'sans'} --neighbor-eq"), faire)


def entree_logique_p0(rel):
    def faire(e, d):
        sha = fichier_source(d / "source.bin", 300000, 20)
        e["valeurs"]["source"] = {"octets": 300000, "graine": 20, "sha256": sha}
        rel.lancer([rel.bin("vorqalux-lab"), "logical", "source.bin", "--store", "magasin", "--loss", "0.1",
                    "--seed", "1", "--lanes", "bhvd", "--trace", "trace.jsonl", "--progress", "0", "--json"], d,
                   sortie=d / "logical.json", erreurs=d / "console_erreurs.txt")
        rel.fichier(e, d / "logical.json", "logical.json", "json")
        rel.fichier(e, d / "trace.jsonl", "trace.jsonl", "jsonl")
        e["valeurs"].update(prendre(lire_json(d / "logical.json"), "status", "packets_sent", "packets_lost",
                                    "slots_per_lane", "sha256_out"))
    rel.executer(rel.nouvelle("reception/p0/logique", "reception", "SIMULATION",
                              "transport logique P0 sans optique (paquets émis, 10 % de pertes, graine 1, "
                              "récepteur vq-rx)"), faire)


def entree_optique_p0(rel, serie=False):
    def faire(e, d):
        sha = fichier_source(d / "source.bin", 20000, 21)
        e["valeurs"]["source"] = {"octets": 20000, "graine": 21, "sha256": sha}
        rel.lancer([rel.bin("vorqalux-lab"), "sim", "source.bin", "--store", "magasin", "--preset", "typical",
                    "--seed", "1", "--max-seconds", "60", "--progress", "0", "--tx-report", "bilan_tx.json",
                    "--json"] + (["--serial-demod"] if serie else []), d,
                   sortie=d / "sim.json", erreurs=d / "console_erreurs.txt")
        rel.fichier(e, d / "sim.json", "sim.json", "json", ancre=ANCRE_P0_BILAN)
        rel.fichier(e, d / "bilan_tx.json", "bilan_tx.json", "json", ancre=ANCRE_P0_BILAN)
        e["valeurs"].update(prendre(lire_json(d / "sim.json"), "status", "manifest_id"))
    rel.executer(rel.nouvelle(f"reception/p0/optique-synthetique{'-serie' if serie else ''}", "reception",
                              "SIMULATION",
                              "boucle optique P0 synthétique complète (vorqalux-lab sim, canal typical de vq-sim, "
                              "graine 1) : modulation, caméra simulée, démodulation vq-phy "
                              + ("SÉQUENTIELLE (--serial-demod, indépendante du nombre de fils)" if serie
                                 else "(tuiles en parallèle, réglage par défaut)") + ", récepteur vq-rx"), faire)


def entree_decode_frames(rel):
    def faire(e, d):
        sha = fichier_source(d / "source.bin", 20000, 22)
        e["valeurs"]["source"] = {"octets": 20000, "graine": 22, "sha256": sha}
        rel.lancer([rel.bin("vorqalux-lab"), "export-frames", "source.bin", "--out", "trames", "--count", "200",
                    "--scale", "1", "--refresh", "20", "--schedule", "joint:64", "--json"], d,
                   sortie=d / "export.json")
        rel.fichier(e, d / "export.json", "export.json", "json")
        rel.lancer([rel.bin("vorqalux-lab"), "decode-frames", "trames", "--store", "magasin", "--trace", "trace.jsonl",
                    "--progress-every", "0", "--json"], d, sortie=d / "decode_frames.json",
                   erreurs=d / "console_erreurs.txt")
        rel.fichier(e, d / "decode_frames.json", "decode_frames.json", "json")
        rel.fichier(e, d / "trace.jsonl", "trace.jsonl", "jsonl")
        e["valeurs"].update(prendre(lire_json(d / "decode_frames.json"), "status", "frames_total",
                                    "verified_chunks", "final_file.sha256"))
    rel.executer(rel.nouvelle("reception/p0/decode-frames", "reception", "SIMULATION",
                              "réception P0 sur images : 200 présentations exportées en PNG (joint:64, 20 Hz "
                              "déclarés) rejouées par vorqalux-lab decode-frames (Demodulator puis Receiver)"), faire)


def entree_logique_ff1(rel):
    def faire(e, d):
        rel.lancer([rel.bin("vorqalux-lab"), "fast-logical", "--work", "w", "--size", "1Mio", "--gen-seed", "1",
                    "--code", "1", "--width", "1280", "--height", "800", "--module", "8",
                    "--block-loss", "0.05", "--state-loss", "0.02", "--seed", "1", "--csv", "etats.csv",
                    "--json"], d, sortie=d / "fast_logical.json", erreurs=d / "console_erreurs.txt")
        rel.fichier(e, d / "fast_logical.json", "fast_logical.json", "json")
        if (d / "etats.csv").exists():
            rel.fichier(e, d / "etats.csv", "etats.csv", "csv")
    rel.executer(rel.nouvelle("reception/ff1/logique", "reception", "SIMULATION",
                              "transport logique FF1 sans rendu (FastCarousel, 5 % de blocs et 2 % d'états "
                              "perdus, graine 1, récepteur vq-rx)"), faire)


CROISE = "reception/ff1/croise-synthetique"
# Magasin d'une première passe partielle de l'essai croisé, archivé AVANT la migration (MIG-9 :
# « rouvrir un magasin créé avant »).
MAGASIN_AVANT = Path("research") / "reports" / "data" / "empreintes_reference" / "magasin_avant"
# Coupure des deux passes partielles (images de l'essai croisé : 140).
COUPURE = "60"


def entree_croise(rel):
    def faire(e, d):
        bash = rel.bash
        if not bash:
            raise NonExecute("bash introuvable (VORQALUX_BASH)")
        w = d / "croise"
        croise = rel.racine / "research" / "tools" / "ff1_croise.sh"
        rel.lancer([bash, str(croise), "--work", str(w), "--no-build", "--keep"], d,
                   sortie=d / "console.txt", erreurs=d / "console_erreurs.txt",
                   env={"CARGO_TARGET_DIR": str(rel.cible)})
        supp = {"render_threads": "nombre de fils de rendu choisi par défaut selon la machine (sans effet "
                                  "sur les images)", **SUPP_JOURNAL}
        rel.fichier(e, w / "source.bin", "source.bin", "brut")
        rel.fichier(e, w / "tx" / "states.jsonl", "tx/states.jsonl", "jsonl", supp=supp)
        rel.fichier(e, w / "tx" / "states.raw", "tx/states.raw", "brut")
        rel.fichier(e, w / "tx_txlog.jsonl", "tx_txlog.jsonl", "jsonl", supp=supp, ancre=ANCRE_FF1)
        rel.fichier(e, w / "tx_report.json", "tx_report.json", "json", supp=supp)
        rel.fichier(e, w / "synth.json", "synth.json", "json")
        rel.fichier(e, w / "cap" / "meta.json", "cap/meta.json", "json")
        rel.fichier(e, w / "cap" / "frames.jsonl", "cap/frames.jsonl", "jsonl")
        rel.fichier(e, w / "cap" / "luma.raw", "cap/luma.raw", "brut")
        rel.fichier(e, w / "cap" / "truth_sim.jsonl", "cap/truth_sim.jsonl", "jsonl")
        rel.fichier(e, w / "cap" / "synth_channel.json", "cap/synth_channel.json", "json")
        rel.fichier(e, w / "cap" / "synth.json", "cap/synth.json", "json")
        rel.fichier(e, w / "cap" / "txlog.csv", "cap/txlog.csv", "csv")
        fichiers_fast_decode(rel, e, d, w / "dec", "dec/")
        rel.fichier(e, w / "dec" / "rapport" / "summary.txt", "dec/rapport/summary.txt", "texte",
                    lignes_retirees=FAST_DECODE_TEXTE)
        rel.fichier(e, w / "decode.json", "decode.json", "json", supp=SUPP_FAST_DECODE)
        rel.fichier(e, w / "recoupement.csv", "recoupement.csv", "csv")
        rel.fichier(e, w / "recoupement.json", "recoupement.json", "json")
    # Purge différée : la capture synthétique (cap/luma.raw) sert aux entrées qui suivent.
    return rel.executer(rel.nouvelle(CROISE, "reception", "SIMULATION",
                                     "research/tools/ff1_croise.sh --keep (réglages par défaut, mode petit) : émetteur réel "
                                     "hors écran, caméra synthétique vq-sim, récepteur hors ligne fast-decode "
                                     "(tous les cœurs), recoupement"), faire, purger=False)


def capture_croise(rel, statut):
    """Dossier de l'essai croisé et SHA-256 de sa source, pour les entrées qui rejouent sa capture."""
    if statut in (None, "NOT RUN"):
        raise NonExecute(f"essai croisé {CROISE} non exécuté")
    w = rel.dossier(CROISE) / "croise"
    if statut != "OK" or not (w / "cap" / "luma.raw").is_file():
        raise Echec(f"capture de l'essai croisé absente ({CROISE} : {statut})")
    return w, sha256_fichier(w / "source.bin")


def fichiers_magasin(rel, e, magasin, prefixe, role="sortie"):
    for p in sorted(magasin.rglob("*")):
        if p.is_file():
            rel.fichier(e, p, f"{prefixe}{p.relative_to(magasin).as_posix()}", "brut", role=role)


def entree_croise_un_fil(rel, statut):
    def faire(e, d):
        w, sha = capture_croise(rel, statut)
        rel.lancer([rel.bin("vorqalux-lab"), "fast-decode", "--capture", "cap", "--out", str(d / "dec"),
                    "--expect-sha256", sha, "--threads", "1", "--progress-every", "0", "--json"], w,
                   sortie=d / "decode.json", erreurs=d / "console_erreurs.txt")
        fichiers_fast_decode(rel, e, d, d / "dec", "dec/")
        rel.fichier(e, d / "decode.json", "decode.json", "json", supp=SUPP_FAST_DECODE)
        e["valeurs"]["codes.csv identique au décodage tous cœurs de l'essai croisé"] = (
            sha256_fichier(d / "dec" / "rapport" / "codes.csv") == sha256_fichier(w / "dec" / "rapport" / "codes.csv"))
    rel.executer(rel.nouvelle("reception/ff1/croise-un-fil", "reception", "SIMULATION",
                              "capture de l'essai croisé redécodée par fast-decode --threads 1 (indépendance "
                              "du nombre de fils)"), faire)


def entree_croise_reprise(rel, statut):
    def faire(e, d):
        w, sha = capture_croise(rel, statut)
        out = d / "rep"
        base = [rel.bin("vorqalux-lab"), "fast-decode", "--capture", "cap", "--out", str(out), "--expect-sha256", sha,
                "--progress-every", "0", "--json"]
        code, _, _ = rel.lancer(base + ["--frames", f"..{COUPURE}"], w, sortie=d / "passe1.json",
                                erreurs=d / "passe1_erreurs.txt", codes_admis=(0, 2))
        fichiers_fast_decode(rel, e, d, out, "passe1/", cle="passe1")
        e["valeurs"]["passe1"]["code"] = code
        rel.fichier(e, d / "passe1.json", "passe1.json", "json", supp=SUPP_FAST_DECODE)
        fichiers_magasin(rel, e, out / "store", "passe1/store/")
        if rel.args.exporter_magasin:
            cible = Path(rel.args.exporter_magasin)
            shutil.copytree(out / "store", cible / "store")
            shutil.copy2(out / "reprise.json", cible / "reprise.json")
            print(f"  magasin de la passe 1 exporté : {cible}", flush=True)
        rel.lancer(base + ["--frames", f"{COUPURE}..", "--resume"], w, sortie=d / "passe2.json",
                   erreurs=d / "passe2_erreurs.txt")
        fichiers_fast_decode(rel, e, d, out, "passe2/", cle="passe2")
        rel.fichier(e, d / "passe2.json", "passe2.json", "json", supp=SUPP_FAST_DECODE)
        e["valeurs"]["passe2"].update(prendre(lire_json(d / "passe2.json"), "resume"))
    rel.executer(rel.nouvelle("reception/ff1/croise-reprise", "reception", "SIMULATION",
                              f"reprise persistante : fast-decode --frames ..{COUPURE} puis --frames {COUPURE}.. "
                              "--resume sur le même magasin (capture de l'essai croisé) ; magasin après la "
                              "première passe haché octet pour octet"), faire)


def entree_magasin_avant(rel, statut):
    def faire(e, d):
        archive = rel.racine / MAGASIN_AVANT
        if not (archive / "store").is_dir():
            raise NonExecute(f"magasin archivé absent ({MAGASIN_AVANT.as_posix()})")
        w, sha = capture_croise(rel, statut)
        fichiers_magasin(rel, e, archive, "magasin_avant/", role="entrée")
        out = d / "mag"
        shutil.copytree(archive, out)
        rel.lancer([rel.bin("vorqalux-lab"), "fast-decode", "--capture", "cap", "--out", str(out), "--expect-sha256", sha,
                    "--frames", f"{COUPURE}..", "--resume", "--progress-every", "0", "--json"], w,
                   sortie=d / "decode.json", erreurs=d / "console_erreurs.txt")
        fichiers_fast_decode(rel, e, d, out, "mag/")
        rel.fichier(e, d / "decode.json", "decode.json", "json", supp=SUPP_FAST_DECODE)
        e["valeurs"].update(prendre(lire_json(d / "decode.json"), "resume"))
    rel.executer(rel.nouvelle("reception/ff1/magasin-avant-reprise", "reception", "SIMULATION",
                              f"magasin d'une première passe (--frames ..{COUPURE}) créé AVANT la migration et "
                              f"archivé ({MAGASIN_AVANT.as_posix()}), rouvert par fast-decode --frames "
                              f"{COUPURE}.. --resume : format sur disque relu, fichier vérifié"), faire)


# Session rapide native (vq-ffi FastSession) : soumission sans cadence (--free), file d'entrée
# assez grande pour toute la capture et sans dégradation graduée, pour qu'aucune image ne soit
# refusée ni retirée selon la vitesse de la machine.
CONFIG_FFI = '{"accept":"first","fingerprint":true,"input_queue":4096,"degrade":false}'
FFI_STABLES = ("abi", "status", "reason", "final_file.size", "final_file.sha256", "final_file.safe_name",
               "final_file.manifest_id", "final_file.manifest_sha256", "final_file.sha256_reread",
               "snapshot.profile", "snapshot.state", "snapshot.frames", "snapshot.states", "snapshot.blocks",
               "snapshot.manifest", "snapshot.progress", "snapshot.fingerprint", "snapshot.pipeline.counters",
               "snapshot.config")
FFI_INSTABLE = ("bilan.json hors des chemins relevés (FFI_STABLES) : durées, latences, occupation des fils, "
                "débits, et compteurs d'ingestion et de vq-rx qui dépendent de l'instant où le décodage "
                "RaptorQ, sur ses propres fils, termine un chunk (constaté en relançant : symbols_stored, "
                "symbols_unique, records_reclaimed, seconds_useful_to_complete varient) ; seule la structure "
                "est relevée")


def entree_ffi_replay(rel, statut):
    def faire(e, d):
        w, _ = capture_croise(rel, statut)
        exe = rel.exemple("vq_ffi_fast_replay")
        if not Path(exe).is_file():
            raise Echec("exemple vq_ffi_fast_replay absent (construction)")
        rel.lancer([exe, "--capture", str(w / "cap"), "--store", "magasin", "--config", CONFIG_FFI, "--free",
                    "--out", "bilan.json"], d, sortie=d / "console.txt", erreurs=d / "console_erreurs.txt")
        bilan = lire_json(d / "bilan.json")
        ecrire_texte(d / "bilan_stable.json", json_canonique(prendre(bilan, *FFI_STABLES)))
        rel.fichier(e, d / "bilan_stable.json", "bilan_stable.json (chemins FFI_STABLES de bilan.json)", "json")
        rel.fichier(e, d / "bilan.json", "bilan.json", "schema", supp={"(valeurs)": FFI_INSTABLE})
        e["valeurs"].update(prendre(bilan, "status", "snapshot.fingerprint.states",
                                    "snapshot.fingerprint.blocks_decoded", "snapshot.fingerprint.decode_sha256",
                                    "snapshot.fingerprint.blocks_sha256", "snapshot.fingerprint.states_sha256",
                                    "final_file.sha256"))
    rel.executer(rel.nouvelle("reception/ff1/ffi-fast-replay-croise", "reception", "SIMULATION",
                              "capture de l'essai croisé rejouée dans la session rapide native de vq-ffi "
                              "(exemple vq_ffi_fast_replay, --free, file de 4096 images, sans dégradation) : "
                              "empreintes de décodage, compteurs, fichier reconstruit"), faire)


def partie_reception(rel):
    for eg in (False, True):
        entree_fr3(rel, eg)
    for eg in (False, True):
        entree_fr3_labreplay(rel, eg)
    entree_logique_p0(rel)
    entree_logique_ff1(rel)
    entree_optique_p0(rel)
    entree_optique_p0(rel, serie=True)
    entree_decode_frames(rel)
    statut = entree_croise(rel)
    entree_croise_un_fil(rel, statut)
    entree_croise_reprise(rel, statut)
    entree_magasin_avant(rel, statut)
    entree_ffi_replay(rel, statut)
    rel.purger(rel.dossier(CROISE))


# ---------------------------------------------------------------------------------------------
# Partie FORMATS.

MOTIFS_VECTEURS = ["docs/spec/fixtures/*", "crates/*/tests/vectors/*", "crates/*/tests/oracle/*", "tools/sim/fixtures/*",
                   "apps/cli/tests/fixtures/**", "apps/android/app/src/test/resources/native-fixtures/*",
                   "apps/android/app/src/testDebug/resources/bench-fixtures/**", "docs/spec/reference_vectors.py",
                   "docs/spec/research_vectors.py", "docs/spec/v3_vectors.py"]

# (paquet, cible de test, variables d'environnement : fichier écrit par le test)
TESTS_RUST = [
    ("vq-fast", "ff1_golden", {}),
    ("vq-fast", "lab_frame", {}),
    ("vq-softfec", "int_vectors", {}),
    ("vq-softfec", "lab_conformance", {}),
    ("vq-wire", "fixtures", {}),
    ("vq-content", "fixtures", {}),
    ("vq-phy", "oracle_p0", {}),
    ("vq-sched", "r1s", {}),
    ("vq-sched", "p0_order", {}),
    ("vq-ffi", "diagnostics_e2e", {"VQ_WRITE_SNAPSHOT_FIXTURE": "snapshot_diagnostics_tiles.json",
                                   "VQ_WRITE_DUMP_FIXTURE": "snapshot_frame_dump.json"}),
    ("vq-ffi", "funnel_e2e", {"VQ_WRITE_FUNNEL_FIXTURE": "snapshot_funnel.json",
                              "VQ_WRITE_FUNNEL_TRACE": "funnel_trace.jsonl",
                              "VQ_WRITE_FUNNEL_RESUMED_FIXTURE": "snapshot_funnel_resumed.json"}),
    ("vorqalux-lab", "txlog_fixture", {}),
    ("vorqalux-lab", "ff1h_e2e", {}),
    ("vorqalux-desktop", "ff1_croise", {}),
    # Contrôles nommés par le plan de migration (MIG-2 bis, MIG-4, MIG-5, MIG-6 bis, MIG-7,
    # MIG-8a, MIG-9) et reprise persistante.
    ("vq-ffi", "fast_e2e", {}),
    ("vq-ffi", "session_e2e", {}),
    ("vq-ffi", "fast_lifecycle", {}),
    ("vq-ffi", "fast_refusals", {}),
    ("vq-rx", "ff1_transport", {}),
    ("vq-rx", "resume", {}),
    ("vorqalux-lab", "ff1_decode", {}),
    ("vorqalux-lab", "t07_resume", {}),
    ("vq-phy", "demod_t04", {}),
    ("vq-phy", "demod_channel", {}),
    ("vq-fountain", "conformance", {}),
    ("vq-fountain", "roundtrip", {}),
    ("vq-sched", "joint", {}),
    ("vq-sched", "emission_counters", {}),
    ("vq-fast", "ff1_mixed", {}),
    # Sans --ignored : seul `hardware_selftest_every_display` (ignoré) ouvre un plein écran ; les
    # autres sont refusés avant toute fenêtre ou passent par --offscreen / simulate.
    ("vorqalux-desktop", "cli", {}),
]
# Nom de paquet employé dans le NOM des entrées `formats/test/…`, quand il diffère du paquet
# construit : le paquet de l'application de bureau s'appelait vorqalux-tx avant l'étape MIG-1b,
# celui de l'outil de recherche vorqalux avant IND-I2-13 (paquet vorqalux-lab depuis) ; garder le
# nom d'entrée permet de comparer ses résultats au relevé de référence (seules les commandes
# diffèrent).
NOM_ENTREE_PAQUET = {"vorqalux-desktop": "vorqalux-tx", "vorqalux-lab": "vorqalux"}

# ABI JNI : fonctions exportées par vq-ffi et déclarations `external fun` de l'application.
ABI_RUST = "crates/ffi/src"
ABI_KOTLIN = "apps/android/app/src/main/java/com/vorqalux/receiver/core/NativeCore.kt"
PREFIXE_JNI = "Java_com_vorqalux_receiver_core_NativeCore_"


def entree_vecteurs(rel):
    def faire(e, d):
        _, out, _ = rel.lancer(["git", "ls-files", "-z", "--"] + MOTIFS_VECTEURS, rel.racine)
        noms = sorted(n for n in out.decode("utf-8").split("\0") if n)
        if not noms:
            raise Echec("aucun vecteur figé trouvé")
        for n in noms:
            rel.fichier(e, rel.racine / n, n, "brut", role="vecteur figé")
        e["valeurs"]["fichiers"] = len(noms)
    rel.executer(rel.nouvelle("formats/vecteurs-figes", "formats", "CALCUL",
                              "SHA-256 des vecteurs figés suivis par git (octets tels quels)"), faire)


def entree_oracle(rel, nom, script, args, isole=True):
    def faire(e, d):
        options = ["-I", "-B", "-X", "utf8"] if isole else ["-E", "-s", "-B", "-X", "utf8"]
        rel.lancer([sys.executable] + options + [script] + args, rel.racine, sortie=d / "sortie.txt",
                   erreurs=d / "erreurs.txt")
        rel.fichier(e, d / "sortie.txt", "sortie.txt", "texte")
    rel.executer(rel.nouvelle(f"formats/oracle/{nom}", "formats", "CALCUL",
                              f"oracle Python indépendant : python {script} {' '.join(args)}".strip()), faire)


def entree_oracle_p0(rel):
    def faire(e, d):
        code, _, _ = rel.lancer([sys.executable, "-I", "-B", "-c", "import cv2, numpy"], rel.racine,
                                codes_admis=(0, 1))
        if code != 0:
            raise NonExecute("tools/sim/p0_reference.py exige cv2 et numpy, absents de cet interpréteur ; "
                             "la fixture p0_canvas.json est confrontée au code Rust par le test vq-phy oracle_p0")
        rel.lancer([sys.executable, "-I", "-B", "-X", "utf8", "tools/sim/p0_reference.py", "--check"], rel.racine,
                   sortie=d / "sortie.txt", erreurs=d / "erreurs.txt")
        rel.fichier(e, d / "sortie.txt", "sortie.txt", "texte")
    rel.executer(rel.nouvelle("formats/oracle/p0_reference", "formats", "CALCUL",
                              "oracle Python du canvas P0 (tools/sim/p0_reference.py --check)"), faire)


def resultats_tests(texte):
    lignes = []
    for l in texte.splitlines():
        m = re.match(r"^test (\S+) \.\.\. (.*)$", l)
        if m:
            lignes.append(f"test {m.group(1)} ... {m.group(2).strip()}")
        elif l.startswith("test result:"):
            lignes.append(re.sub(r"; finished in [0-9.]+s", "", l.strip()))
    return sorted(lignes)


def entree_test(rel, paquet, test, ecrits):
    def faire(e, d):
        env = {k: str(d / v) for k, v in ecrits.items()}
        code, out, err = rel.lancer(["cargo", "test", "--locked", "--offline", "-j", "4", "-p", paquet,
                                     "--test", test, "--", "--test-threads=4"], rel.racine,
                                    sortie=d / "sortie.txt", erreurs=d / "erreurs.txt", env=env,
                                    codes_admis=(0, 101))
        lignes = resultats_tests(out.decode("utf-8", "replace"))
        ecrire_texte(d / "resultats.txt", "\n".join(lignes) + "\n")
        rel.fichier(e, d / "resultats.txt", "resultats.txt (lignes « test » triées, durée retirée)", "texte")
        for v in ecrits.values():
            p = d / v
            rel.fichier(e, p, v, "schema-jsonl" if p.suffix == ".jsonl" else "schema",
                        feuilles=FEUILLES_SCHEMA.get(v))
        e["valeurs"]["resultat"] = [l for l in lignes if l.startswith("test result:")]
        if code != 0:
            raise Echec(f"cargo test -p {paquet} --test {test} : code {code} ; "
                        + " ; ".join(l for l in lignes if "FAILED" in l))
    e = rel.nouvelle(f"formats/test/{NOM_ENTREE_PAQUET.get(paquet, paquet)}/{test}", "formats", "TEST",
                     f"cargo test -p {paquet} --test {test} (profil de test) : liste des tests et résultat"
                     + (" ; fichiers JSON écrits par le test" if ecrits else ""))
    rel.executer(e, faire)


def _espaces(t):
    """Espaces normalisés ; virgule finale d'une liste de paramètres retirée."""
    return re.sub(r"\s+", " ", t).strip().rstrip(",").strip()


def entree_abi_jni(rel):
    def faire(e, d):
        rust = []
        for p in sorted((rel.racine / ABI_RUST).rglob("*.rs")):
            texte = p.read_text(encoding="utf-8")
            for m in re.finditer(r"fn\s+(Java_\w+)\s*(?:<[^>]*>)?\s*\((.*?)\)\s*(->\s*[^{]+?)?\s*\{", texte, re.S):
                rust.append(f"rust {m.group(1)}({_espaces(m.group(2))}){' ' + _espaces(m.group(3)) if m.group(3) else ''}")
        kotlin = []
        texte = (rel.racine / ABI_KOTLIN).read_text(encoding="utf-8")
        for m in re.finditer(r"external\s+fun\s+(\w+)\s*\((.*?)\)\s*(:\s*[\w<>?,. ]+?)?\s*$", texte, re.S | re.M):
            kotlin.append(f"kotlin {m.group(1)}({_espaces(m.group(2))}){_espaces(m.group(3)) if m.group(3) else ''}")
        if not rust or not kotlin:
            raise Echec("aucune fonction JNI trouvée")
        ecrire_texte(d / "abi_jni.txt", "".join(l + "\n" for l in sorted(rust) + sorted(kotlin)))
        rel.fichier(e, d / "abi_jni.txt", "abi_jni.txt (signatures relevées, espaces normalisés)", "texte")
        noms_rust = {re.match(r"rust (\w+)", l).group(1).removeprefix(PREFIXE_JNI) for l in rust}
        noms_kotlin = {re.match(r"kotlin (\w+)", l).group(1) for l in kotlin}
        e["valeurs"].update({"fonctions_rust": len(rust), "declarations_kotlin": len(kotlin),
                             "memes_noms": noms_rust == noms_kotlin,
                             "sha256_noms": sha256_octets("".join(n + "\n" for n in sorted(noms_rust)).encode())})
    rel.executer(rel.nouvelle("formats/abi-jni", "formats", "CALCUL",
                              f"ABI JNI : signatures `fn Java_*` de {ABI_RUST} et `external fun` de "
                              f"NativeCore.kt (expressions régulières, triées)"), faire)


def partie_formats(rel):
    entree_vecteurs(rel)
    entree_abi_jni(rel)
    entree_oracle(rel, "reference_vectors", "docs/spec/reference_vectors.py", ["--check"])
    entree_oracle(rel, "research_vectors", "docs/spec/research_vectors.py", ["--check"], isole=False)
    entree_oracle(rel, "v3_vectors", "docs/spec/v3_vectors.py", ["--check"])
    entree_oracle(rel, "r1s_vectors", "crates/sched/tests/oracle/r1s_vectors.py", [])
    entree_oracle_p0(rel)
    for paquet, test, ecrits in TESTS_RUST:
        entree_test(rel, paquet, test, ecrits)


# ---------------------------------------------------------------------------------------------
# Partie OUTILS (entrées évolutives).


def partie_outils(rel):
    def faire_simple(fmt):
        def faire(e, d):
            sortie = d / f"check_deps.{'txt' if fmt == 'texte' else 'json'}"
            rel.lancer([sys.executable, "-I", "-B", "-X", "utf8", "tools/check_deps.py", "--format", fmt,
                        "--sortie", str(sortie)], rel.racine, sortie=d / "console.txt")
            rel.fichier(e, sortie, sortie.name, "brut")
        return faire

    def faire_arbre(e, d):
        brut = d / "cargo_tree_normal.txt"
        rel.lancer([sys.executable, "-I", "-B", "-X", "utf8", "tools/check_deps.py", "--cargo-tree",
                    "--cargo-tree-brut", str(brut), "--format", "texte", "--sortie",
                    str(d / "check_deps_cargo_tree.txt")], rel.racine, sortie=d / "console.txt")
        rel.lancer([sys.executable, "-I", "-B", "-X", "utf8", "tools/check_deps.py", "--cargo-tree-depuis",
                    str(brut), "--format", "json", "--sortie", str(d / "check_deps_cargo_tree.json")],
                   rel.racine, sortie=d / "console2.txt")
        for n in ("cargo_tree_normal.txt", "check_deps_cargo_tree.txt", "check_deps_cargo_tree.json"):
            rel.fichier(e, d / n, n, "brut")

    for fmt in ("texte", "json"):
        rel.executer(rel.nouvelle(f"outils/check_deps/{fmt}", "outils", "CALCUL",
                                  f"tools/check_deps.py --format {fmt} (évolutif : change au fil de la migration)",
                                  invariant=False), faire_simple(fmt))
    rel.executer(rel.nouvelle("outils/check_deps/cargo-tree", "outils", "CALCUL",
                              "tools/check_deps.py confronté à cargo tree (texte, brut, JSON relu) ; "
                              "évolutif", invariant=False), faire_arbre)


# ---------------------------------------------------------------------------------------------
# Contexte, construction, écriture, comparaison.


def git(racine, *args):
    p = subprocess.run(["git", *args], cwd=racine, capture_output=True)
    if p.returncode != 0:
        raise SystemExit(f"git {' '.join(args)} : {p.stderr.decode('utf-8', 'replace')}")
    return p.stdout.decode("utf-8")


def version(cmd):
    try:
        return subprocess.run(cmd, capture_output=True, text=True).stdout.strip() or None
    except OSError:
        return None


def construire(rel, contexte):
    binaires = [Path(rel.bin("vorqalux-lab")), Path(rel.bin("vorqalux")), Path(rel.exemple("vq_ffi_fast_replay"))]
    avant = {b.name: sha256_fichier(b) if b.exists() else None for b in binaires}
    commandes = [
        # Binaires du produit, puis, dans une commande à part (l'unification des features de
        # cargo dépend des paquets demandés ensemble : les binaires restent ceux d'un `cargo
        # build -p vorqalux-lab -p vorqalux-desktop` ; avant IND-I2-13, paquet et binaire vorqalux
        # pour l'outil de recherche, binaire vorqalux-tx pour l'application, paquet nommé
        # vorqalux-tx avant MIG-1b), l'exemple de rejeu natif de vq-ffi.
        ["cargo", "build", "--release", "--locked", "--offline", "-j", "4", "-p", "vorqalux-lab", "-p",
         "vorqalux-desktop"],
        ["cargo", "build", "--release", "--locked", "--offline", "-j", "4", "-p", "vq-ffi", "--example",
         "vq_ffi_fast_replay"],
    ]
    if not rel.args.sans_construction:
        for i, cmd in enumerate(commandes):
            print(f"- construction release : {' '.join(cmd[2:])}", flush=True)
            rel.lancer(cmd, rel.racine, sortie=rel.travail / f"construction_{i + 1}.txt",
                       erreurs=rel.travail / f"construction_{i + 1}_erreurs.txt")
    apres = {}
    for b in binaires:
        if not b.exists():
            raise SystemExit(f"binaire absent : {rel.masquer(str(b))}")
        apres[b.name] = sha256_fichier(b)
    contexte["binaires"] = apres
    contexte["binaires_reconstruits"] = avant != apres
    contexte["construction"] = "non demandée (--sans-construction)" if rel.args.sans_construction else \
        " ; ".join(" ".join(c) for c in commandes)
    rel.labreplay = None
    if rel.args.labreplay:
        cible_lr = Path(os.environ.get("VORQALUX_LABREPLAY_TARGET") or (rel.cible.parent / "ff1-labreplay"))
        rel.ajouter_marqueur(cible_lr.resolve(), "<cible_labreplay>")
        verrou = rel.racine / "crates" / "fast" / "labreplay" / "Cargo.lock"
        existait = verrou.exists()
        if not rel.args.sans_construction:
            try:
                rel.lancer(["cargo", "build", "--release", "--offline", "-j", "4", "--manifest-path",
                            "crates/fast/labreplay/Cargo.toml"], rel.racine,
                           sortie=rel.travail / "construction_labreplay.txt",
                           erreurs=rel.travail / "construction_labreplay_erreurs.txt",
                           env={"CARGO_TARGET_DIR": str(cible_lr)})
            finally:
                if not existait and verrou.exists():
                    verrou.unlink()
        rel.labreplay = str(cible_lr / "release" / f"ff1-labreplay{rel.exe}")
        if Path(rel.labreplay).exists():
            contexte["binaires"]["ff1-labreplay" + rel.exe] = sha256_fichier(rel.labreplay)


def statut_git(racine):
    return git(racine, "status", "--porcelain=v1", "--untracked-files=all").splitlines()


def empreintes_releve(entrees):
    """(empreinte globale, empreinte invariante) : SHA-256 des couples (nom, empreinte) de toutes
    les entrées, puis des seules entrées invariantes (les entrées évolutives `outils/*` changent
    par construction au fil de la migration)."""
    def h(liste):
        return sha256_octets(json_canonique([{k: e[k] for k in ("nom", "sha256")} for e in liste]).encode())
    entrees = sorted(entrees, key=lambda e: e["nom"])
    return h(entrees), h([e for e in entrees if e.get("invariant", True)])


def ecrire_releve(rel, contexte, sortie):
    entrees = sorted(rel.entrees, key=lambda e: e["nom"])
    globale, invariante = empreintes_releve(entrees)
    releve = {"format": FORMAT, "contexte": contexte, "entrees": entrees, "empreinte_globale": globale,
              "empreinte_invariante": invariante}
    ecrire_texte(sortie / "releve.json", json_canonique(releve))
    lignes = [f"Relevé des empreintes de référence ({FORMAT})",
              f"révision {contexte['revision']} ; arbre modifié : {'oui' if contexte['arbre'] else 'non'}",
              f"empreinte globale (noms et SHA-256 de toutes les entrées, évolutives comprises) : {globale}",
              f"empreinte invariante (entrées invariantes seulement : témoin d'identité) : {invariante}", ""]
    for b, s in sorted(contexte["binaires"].items()):
        lignes.append(f"binaire {b} : {s}")
    lignes.append("")
    for e in entrees:
        etiquette = e["statut"] if e["statut"] != "OK" else e["nature"]
        lignes.append(f"[{etiquette}] {e['nom']}{'' if e['invariant'] else ' (évolutive)'} : {e['sha256']}")
        if e.get("raison"):
            lignes.append(f"    raison : {e['raison'].splitlines()[0]}")
        for c in e["commandes"]:
            lignes.append(f"    $ {c}")
        for f in e["fichiers"]:
            lignes.append(f"    {f['sha256']}  {f['nom']} ({f['role']} ; {f['normalisation']})")
        if e["champs_retires"]:
            lignes.append("    champs retirés : " + ", ".join(c["champ"] for c in e["champs_retires"]))
    ecrire_texte(sortie / "releve.txt", "\n".join(lignes) + "\n")
    journal = ["# Journal des commandes (durées et dossiers : informatifs, hors relevé)"]
    for j in rel.journal:
        journal.append(f"[{j['code']}] {j['duree_s']:.1f} s (essai {j['essai']}, dossier {j['dossier']}) {j['commande']}")
    ecrire_texte(sortie / "journal.txt", "\n".join(journal) + "\n")
    return releve


def comparer(ref, cur, invariants_seulement=False):
    """Liste des écarts entre deux relevés (entrées seulement ; le contexte est informatif)."""
    ecarts, infos = [], []
    r = {e["nom"]: e for e in ref["entrees"]}
    c = {e["nom"]: e for e in cur["entrees"]}
    for nom in sorted(set(r) | set(c)):
        a, b = r.get(nom), c.get(nom)
        ref_e = a or b
        if invariants_seulement and not ref_e.get("invariant", True):
            continue
        if a is None:
            ecarts.append(f"{nom} : absente de la référence")
            continue
        if b is None:
            ecarts.append(f"{nom} : absente du relevé comparé")
            continue
        # Empreinte d'entrée recalculée sur son contenu : un relevé corrompu ou retouché à la
        # main ne passe pas pour identique.
        for quel, x in (("référence", a), ("relevé comparé", b)):
            if empreinte_entree(x) != x.get("sha256"):
                ecarts.append(f"{nom} : empreinte d'entrée incohérente avec son contenu ({quel})")
        if a["statut"] != b["statut"]:
            ecarts.append(f"{nom} : statut {a['statut']} -> {b['statut']}")
        if a["commandes"] != b["commandes"]:
            ecarts.append(f"{nom} : commandes différentes")
        fa = {f["nom"]: f for f in a["fichiers"]}
        fb = {f["nom"]: f for f in b["fichiers"]}
        for n in sorted(set(fa) | set(fb)):
            if n not in fa or n not in fb:
                ecarts.append(f"{nom} : fichier {n} {'absent de la référence' if n not in fa else 'absent'}")
            elif fa[n]["sha256"] != fb[n]["sha256"]:
                ecarts.append(f"{nom} : {n} {fa[n]['sha256']} -> {fb[n]['sha256']}")
        for k in sorted(set(a["valeurs"]) | set(b["valeurs"])):
            if a["valeurs"].get(k) != b["valeurs"].get(k):
                ecarts.append(f"{nom} : valeur {k} : {a['valeurs'].get(k)!r} -> {b['valeurs'].get(k)!r}")
        if a["champs_retires"] != b["champs_retires"]:
            ecarts.append(f"{nom} : champs retirés différents")
        if a["sha256"] != b["sha256"] and not any(x.startswith(nom + " :") for x in ecarts):
            ecarts.append(f"{nom} : empreinte d'entrée différente")
    for quel, rv in (("référence", ref), ("relevé comparé", cur)):
        globale, invariante = empreintes_releve(rv["entrees"])
        if rv.get("empreinte_globale") != globale or rv.get("empreinte_invariante", invariante) != invariante:
            ecarts.append(f"empreinte globale ou invariante incohérente avec les entrées ({quel})")
    for k in sorted(set(ref.get("contexte", {})) | set(cur.get("contexte", {}))):
        va, vb = ref["contexte"].get(k), cur["contexte"].get(k)
        if va != vb:
            infos.append(f"contexte {k} : {json.dumps(va, ensure_ascii=False)} -> {json.dumps(vb, ensure_ascii=False)}")
    return ecarts, infos


def afficher_comparaison(ecarts, infos, ref_nom, cur_nom):
    print(f"comparaison : référence {ref_nom} ; relevé {cur_nom}")
    for i in infos:
        print(f"  (information, hors comparaison) {i}")
    if ecarts:
        print(f"ÉCARTS : {len(ecarts)}")
        for x in ecarts:
            print(f"  {x}")
    else:
        print("aucun écart sur les entrées")


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--travail", help="dossier de travail (neuf ou vide), hors du dépôt")
    ap.add_argument("--sortie", help="dossier du relevé (défaut : <travail>/releve)")
    ap.add_argument("--parties", default="emission,reception,formats,outils")
    ap.add_argument("--filtre", help="expression régulière : n'exécuter que les entrées dont le nom correspond")
    ap.add_argument("--arbre-modifie", action="store_true", help="accepter un arbre de travail modifié")
    ap.add_argument("--sans-construction", action="store_true", help="ne pas lancer cargo build")
    ap.add_argument("--labreplay", action="store_true", help="ajoute ff1-run (ff1-labreplay) sur F-r3")
    ap.add_argument("--garder", action="store_true", help="garder les fichiers de plus de 8 Mio")
    ap.add_argument("--exporter-magasin", help="copie le magasin de la première passe de reception/ff1/"
                    "croise-reprise dans ce dossier (neuf, hors du dépôt) : source de magasin_avant/")
    ap.add_argument("--comparer", help="relevé de référence à comparer")
    ap.add_argument("--releve", help="avec --comparer : relevé existant à comparer (aucune exécution)")
    ap.add_argument("--invariants-seulement", action="store_true",
                    help="--comparer : ignorer les entrées évolutives (outils)")
    args = ap.parse_args()

    if args.comparer and args.releve:
        ref, cur = lire_json(args.comparer), lire_json(args.releve)
        ecarts, infos = comparer(ref, cur, args.invariants_seulement)
        afficher_comparaison(ecarts, infos, Path(args.comparer).name, Path(args.releve).name)
        return 1 if ecarts else 0
    if not args.travail:
        ap.error("--travail exigé (ou --comparer avec --releve)")
    parties = [p for p in args.parties.split(",") if p]
    inconnues = set(parties) - {"emission", "reception", "formats", "outils"}
    if inconnues or not parties:
        ap.error(f"parties inconnues : {sorted(inconnues)}")

    racine = Path(__file__).resolve().parent.parent
    travail = Path(args.travail).resolve()
    if travail.exists() and any(travail.iterdir()):
        print("refus : le dossier de travail n'est pas vide", file=sys.stderr)
        return 2
    try:
        travail.relative_to(racine)
        print("refus : le dossier de travail doit être hors du dépôt", file=sys.stderr)
        return 2
    except ValueError:
        pass
    statut_avant = statut_git(racine)
    if statut_avant and not args.arbre_modifie:
        print("refus : arbre de travail modifié (git status non vide) ; --arbre-modifie pour passer outre",
              file=sys.stderr)
        for l in statut_avant[:20]:
            print(f"  {l}", file=sys.stderr)
        return 2
    if args.exporter_magasin:
        export = Path(args.exporter_magasin).resolve()
        if export.exists() or export.is_relative_to(racine):
            print("refus : --exporter-magasin exige un dossier neuf hors du dépôt", file=sys.stderr)
            return 2
    travail.mkdir(parents=True, exist_ok=True)
    sortie = Path(args.sortie).resolve() if args.sortie else travail / "releve"

    rel = Releve(args, racine)
    contexte = {
        "revision": git(racine, "rev-parse", "HEAD").strip(),
        "arbre": statut_avant,
        "versions": {"rustc": version(["rustc", "-V"]), "cargo": version(["cargo", "-V"]),
                     "python": sys.version.split()[0]},
        "script_sha256": sha256_fichier(Path(__file__)),
        "parties": parties,
        "options": {"filtre": args.filtre, "labreplay": args.labreplay,
                    "sans_construction": args.sans_construction},
        "variables": {v: (v in os.environ) for v in ("VORQALUX_FR3", "VORQALUX_FR3_SHA256",
                                                     "VORQALUX_FR3_FICHIER", "VORQALUX_BASH")},
    }
    t0 = time.monotonic()
    try:
        construire(rel, contexte)
    except Echec as e:
        print(f"ÉCHEC de la construction : {e}", file=sys.stderr)
        return 1
    for partie, fonction in (("emission", partie_emission), ("reception", partie_reception),
                             ("formats", partie_formats), ("outils", partie_outils)):
        if partie in parties:
            print(f"== partie {partie}", flush=True)
            fonction(rel)
    statut_apres = statut_git(racine)
    if statut_apres != statut_avant:
        print("ÉCHEC : l'état git du dépôt a changé pendant le relevé :", file=sys.stderr)
        for l in sorted(set(statut_apres) ^ set(statut_avant)):
            print(f"  {l}", file=sys.stderr)
        rel.echecs += 1
        contexte["arbre_apres"] = statut_apres
    releve = ecrire_releve(rel, contexte, sortie)
    n = {s: sum(1 for e in rel.entrees if e["statut"] == s) for s in ("OK", "NOT RUN", "ECHEC")}
    print(f"relevé : {len(rel.entrees)} entrées ({n['OK']} OK, {n['NOT RUN']} NOT RUN, {n['ECHEC']} ÉCHEC) ; "
          f"empreinte globale {releve['empreinte_globale']} ; empreinte invariante "
          f"{releve['empreinte_invariante']} ; {time.monotonic() - t0:.0f} s")
    print(f"écrit : {rel.masquer(str(sortie / 'releve.json'))}, releve.txt, journal.txt")
    code = 1 if rel.echecs else 0
    if args.comparer:
        ecarts, infos = comparer(lire_json(args.comparer), releve, args.invariants_seulement)
        afficher_comparaison(ecarts, infos, Path(args.comparer).name, "relevé de cette exécution")
        if ecarts:
            code = 1
    return code


if __name__ == "__main__":
    sys.exit(main())
