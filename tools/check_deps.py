#!/usr/bin/env python3
"""Contrôle des règles de dépendance DEP-1 à DEP-5 (docs/product/SDK_ARCHITECTURE.md § 5).

Étape MIG-0 du plan de migration (SDK_ARCHITECTURE.md § 17), ligne IND-I1-01 de docs/backlog.csv.
L'outil lit les Cargo.toml du workspace racine (et le Cargo.lock racine pour un contrôle de
cohérence) sans rien compiler, puis évalue :

* DEP-1 : le graphe normal de l'émission ne contient aucune crate de réception ;
* DEP-2 : le graphe normal de la réception ne contient ni vq-sched ni runtime d'émission ;
* DEP-3 : couches 0 à 2 sans fil, sans horloge système, sans système de fichiers, sans rayon
  (hors features `fs`, `threads`, `timing`, `rayon`) ; contrôle textuel des sources `src/`
  (commentaires et littéraux retirés, éléments `#[cfg(test)]` exclus) et des dépendances rayon ;
* DEP-4 : aucune dépendance directe d'une application (`apps/*`, et depuis le 2026-12-16 les
  paquets d'exemples des SDK, `examples/*`, rangés avec elles en couche 5) aux crates de couche 1
  ou 2, hors outils de recherche (table OUTILS_RECHERCHE : `apps/cli`, décision du 2026-12-11) ; les
  applications sans aucun constat (dépendances internes limitées aux façades, par exemple
  `apps/webcam-rx`, récepteur webcam sur vorqalux-rx) sont listées comme conformes ;
* DEP-5 : seules les dépendances normales comptent ; les dépendances de développement sont
  listées à part (croisements admis).

Les bibliothèques vorqalux-tx et vorqalux-rx de l'architecture cible existent sous forme de
façades de réexport (`crates/vorqalux-rx` depuis MIG-1a, `crates/vorqalux-tx` depuis MIG-1b) ;
le runtime de réception est dans `crates/vorqalux-rx` depuis MIG-7a, celui d'émission dans
`crates/vorqalux-tx` depuis MIG-8c. L'outil évalue DEP-1 et DEP-2 sur
ces façades, reconnues par leur nom hors de `apps/`, et sur des racines de substitution (table
RACINES, justifiée). Une racine de substitution conditionnelle (paquet de `apps/desktop`) n'est
gardée que tant que le fait observable qui la justifie tient (paquet encore nommé `vorqalux-tx`,
aucune façade `vorqalux-tx` hors de `apps/`) : depuis MIG-1b, le paquet s'appelle
`vorqalux-desktop` et la racine est écartée (rubrique « racines écartées »). Pour chaque
constat, il donne les chemins de dépendance complets et l'étape MIG qui les lèvera, ou
« OUVERT » si aucune étape du plan ne les lève ; une échéance de réexamen (dérogation) n'est
jamais présentée comme une levée.

Mode rapport par défaut : code de retour 0 même avec des violations. `--strict` rend 1 s'il
reste une violation non couverte par une dérogation (usage prévu à MIG-6, par exemple avec
`--regles DEP-1,DEP-2` ; tools/ci.sh emploie `--regles DEP-1,DEP-2,DEP-3` depuis MIG-9c). Code 2 : entrée illisible, liste de règles vide ou inconnue, commande
cargo refusée ou en échec. DEP-5 s'applique toujours (seules les dépendances normales entrent
dans DEP-1 à DEP-4) ; elle est acceptée dans `--regles` sans effet, mais ne s'évalue pas seule.

Option `--cargo-tree` : confronte le graphe interne lu dans les Cargo.toml à la sortie de
`cargo tree -e normal --offline --locked --target all --workspace` lancée à la racine (charger
l'environnement par `source tools/env.sh` auparavant). L'outil refuse (code 2) si `--racine`
n'est pas la racine du dépôt git ou si son Cargo.lock n'est pas suivi par git. `cargo tree` ne
compile rien ; l'option `--locked` interdit toute réécriture du Cargo.lock, dont l'empreinte est
vérifiée avant et après. La sortie brute archivée (`--cargo-tree-brut`) porte la commande et la
version de cargo en tête, la racine remplacée par `<racine>` et des séparateurs `/`.

Usage :
    python -I -X utf8 tools/check_deps.py [--format texte|json] [--sortie FICHIER]
        [--regles DEP-1,DEP-2,DEP-3,DEP-4] [--strict]
        [--cargo-tree | --cargo-tree-depuis FICHIER] [--cargo-tree-brut FICHIER]
        [--cargo CHEMIN] [--racine DOSSIER]

Bibliothèque standard seule (Python 3.11, tomllib). Aucun accès réseau, aucune écriture hors des
fichiers demandés par `--sortie` et `--cargo-tree-brut`.
"""

import argparse
import bisect
import hashlib
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

FORMAT = "vorqalux-check-deps-1"
REGLES = ("DEP-1", "DEP-2", "DEP-3", "DEP-4")
# DEP-5 n'est pas une règle à évaluer seule : elle fixe le périmètre (dépendances normales).
REGLES_SANS_EFFET = ("DEP-5",)

# Ordre du plan de migration (SDK_ARCHITECTURE.md § 17).
ETAPES = ("MIG-0", "MIG-1a", "MIG-1b", "MIG-2", "MIG-3", "MIG-4", "MIG-5", "MIG-6",
          "MIG-6 bis", "MIG-7", "MIG-8a", "MIG-8b", "MIG-8c", "MIG-9", "MIG-10")

# Couches cibles (SDK_ARCHITECTURE.md § 3 et § 4), par nom de paquet actuel ou prévu.
# Les applications (`apps/*`) sont en couche 5, sauf une façade `vorqalux-tx` hors de `apps/`.
COUCHES = {
    "vq-wire": "0", "vq-content": "0", "vq-fountain": "0", "vq-frame": "0",
    "vq-softfec": "1", "vq-phy": "1", "vq-fast": "1", "vq-p0": "1", "vq-ff1": "1",
    "vq-sched": "2", "vq-rx": "2",
    "vorqalux-tx": "3", "vorqalux-rx": "3", "vq-sys": "3",
    "vq-ffi": "3-4",
    # Liaison JNI d'émission EXPÉRIMENTALE (lot émission Android du 2026-12-13), au-dessus de la
    # seule façade vorqalux-tx ; bibliothèque libvq_ffi_tx.so distincte de libvq_ffi.so.
    "vq-ffi-tx": "3-4",
    # Couche commune des liaisons (MIG-10a, nom provisoire) : poignées, garde anti-panique,
    # sortie en deux temps ; exposition sans JNI ni code non sûr, aucune dépendance.
    "vq-abi": "4",
    # Interface C 3.0 EXPÉRIMENTALE (MIG-10c, ADR 0018) : aides communes sans symbole exporté
    # (vq-capi) et bibliothèque de réception vorqalux_rx (libvorqalux_rx.so) au-dessus de la
    # façade vorqalux-rx.
    "vq-capi": "4",
    "vorqalux-capi-rx": "4",
    # Bibliothèque C d'émission vorqalux_tx (libvorqalux_tx.so, MIG-10d) au-dessus de la façade
    # vorqalux-tx.
    "vorqalux-capi-tx": "4",
    "vq-sim": "outil",
    # Lecteur des jeux vqlab-capture-1 (MIG-9f, duplication n° 4) : crate d'outil employée par la
    # CLI, devbench et labreplay, hors des façades vorqalux-tx et vorqalux-rx.
    "vq-replay": "outil",
    # Démonstration WebAssembly de MIG-9a (crates/wasm-smoke) : outil de contrôle HORS du
    # workspace (table [workspace] propre, comme crates/fast/devbench) ; l'outil ne lit que les
    # membres du workspace, l'entrée fixe son statut si elle y entrait un jour.
    "vq-wasm-smoke": "outil",
    # Récepteur WebAssembly (crates/web-rx, IND-I3-03) : liaison d'un module (exports C) au-dessus
    # des couches 1 et 2 de la réception, HORS du workspace ; lu tout de même (HORS_WORKSPACE).
    "vq-web-rx": "3-4",
}

# Crates hors du workspace lues quand même (leurs dépendances normales par chemin vers des
# membres), pour être soumises à DEP-1 et DEP-2 comme racines ; absentes du Cargo.lock et de
# `cargo tree --workspace`, donc écartées de ces deux confrontations.
HORS_WORKSPACE = ("crates/web-rx",)

# Outils de recherche : applications hors du champ de DEP-4, au même titre que la crate vq-sim
# (couche « outil »). Elles peuvent dépendre directement des crates de couches 1 et 2 : ce n'est
# ni une dérogation (aucune échéance de réexamen) ni une levée, mais leur statut. DEP-1, DEP-2 et
# DEP-5 ne changent pas. Clé : dossier ; valeur : motif affiché.
OUTILS_RECHERCHE = {
    # Décision du propriétaire du 2026-12-11 (A14, SDK_ARCHITECTURE.md § 20) : la CLI est un outil
    # de recherche ; un exemple de CLI n'employant que les API publiques des SDK est prévu à part.
    "apps/cli": "CLI de recherche (outils, rejeu, analyse, pilotage récepteur) reclassée en outil "
                "de recherche hors DEP-4 par décision du propriétaire du 2026-12-11 (A14, "
                "SDK_ARCHITECTURE.md § 20)",
}

# Dossiers des paquets de couche 5 : applications et, depuis le 2026-12-16, exemples des SDK
# (`examples/rust`, IND-I1-13 et IND-I1-32), soumis à DEP-4 comme une application : un exemple
# n'emploie que les façades vorqalux-tx et vorqalux-rx.
DOSSIERS_COUCHE5 = ("apps/", "examples/")


def est_couche5(dossier):
    return dossier.startswith(DOSSIERS_COUCHE5)


# Racines de substitution : tant que les bibliothèques publiques n'existent pas, la règle est
# évaluée sur les paquets qui en jouent aujourd'hui le rôle (SDK_ARCHITECTURE.md § 2 à § 4).
# `si_nom` : la racine n'est gardée que si le paquet du dossier porte encore ce nom et qu'aucune
# façade de ce nom n'existe hors de `apps/` (fait observable, pas une étiquette d'étape).
# `sortie` : étape prévue où cette condition cesse de tenir ; ce n'est PAS une levée : les
# dépendances restent, elles sortent du périmètre de DEP-1 et relèvent alors de DEP-4.
RACINES = (
    {"regle": "DEP-1", "role": "émission", "dossier": "crates/sched", "si_nom": None,
     "sortie": None,
     "motif": "moteur logique d'émission (couche 2), futur cœur de vorqalux-tx (§ 3)"},
    {"regle": "DEP-1", "role": "émission", "dossier": "apps/desktop", "si_nom": "vorqalux-tx",
     "sortie": "MIG-1b",
     "motif": "porte aujourd'hui le nom de paquet vorqalux-tx et le runtime d'émission (§ 2, "
              "§ 4) ; gardée tant que le paquet s'appelle vorqalux-tx et qu'aucune façade "
              "vorqalux-tx n'existe hors de apps/ (renommage prévu à MIG-1b)"},
    {"regle": "DEP-1", "role": "émission", "dossier": "crates/ffi-tx", "si_nom": None,
     "sortie": None,
     "motif": "liaison JNI d'émission expérimentale au-dessus de la façade vorqalux-tx (lot "
              "émission Android) : ni réception ni liaison de réception dans son graphe"},
    {"regle": "DEP-1", "role": "émission", "dossier": "crates/capi/tx", "si_nom": None,
     "sortie": None,
     "motif": "bibliothèque C d'émission libvorqalux_tx.so (MIG-10d, ADR 0018) au-dessus de la "
              "façade vorqalux-tx : ni réception ni liaison de réception dans son graphe"},
    {"regle": "DEP-2", "role": "réception", "dossier": "crates/rx", "si_nom": None,
     "sortie": None,
     "motif": "moteur logique de réception (couche 2), futur cœur de vorqalux-rx (§ 3)"},
    {"regle": "DEP-2", "role": "réception", "dossier": "crates/web-rx", "si_nom": None,
     "sortie": None,
     "motif": "récepteur WebAssembly (module du composant <vorqalux-receiver>), hors workspace : "
              "aucune crate d'émission dans son graphe"},
    {"regle": "DEP-2", "role": "réception", "dossier": "crates/ffi", "si_nom": None,
     "sortie": None,
     "motif": "liaison JNI au-dessus du runtime de réception, descendu dans vorqalux-rx à "
              "MIG-7a (crates/vorqalux-rx/src/runtime/**, § 4)"},
    {"regle": "DEP-2", "role": "réception", "dossier": "crates/capi/rx", "si_nom": None,
     "sortie": None,
     "motif": "bibliothèque C de réception libvorqalux_rx.so (MIG-10c, ADR 0018) au-dessus de "
              "la façade vorqalux-rx : ni ordonnancement ni émission dans son graphe"},
)
NOTE_SORTIE = {
    "apps/desktop": "sortie du périmètre de DEP-1, pas une levée : après le renommage du paquet "
                    "(MIG-1b), l'application ne joue plus le rôle de racine d'émission et ses "
                    "dépendances à vq-fast et vq-phy relèvent de DEP-4 (voir ce constat) ; "
                    "depuis MIG-8c, le runtime d'émission est dans la façade vorqalux-tx ; "
                    "depuis MIG-8d, l'application ne dépend plus que des façades vorqalux-tx et "
                    "vorqalux-rx (démodulation de l'auto-test, A15 voie 1)",
}

# Cibles interdites. DEP-1 : crates de réception (§ 5) ; vq-ffi et vorqalux-rx y sont ajoutées
# parce qu'elles portent la réception. DEP-2 : vq-sched et les runtimes d'émission (paquet de
# `apps/desktop` jusqu'à MIG-8c, façade vorqalux-tx ensuite), et la liaison JNI d'émission
# vq-ffi-tx (lot émission Android).
INTERDITS_NOMS = {
    "DEP-1": {"vq-rx", "vq-fast", "vq-phy", "vq-ffi", "vorqalux-rx", "vorqalux-capi-rx"},
    "DEP-2": {"vq-sched", "vorqalux-tx", "vq-ffi-tx", "vorqalux-capi-tx"},
}
INTERDITS_DOSSIERS = {"DEP-1": set(), "DEP-2": {"apps/desktop"}}

# Liens présents sous une racine de réception et admis par DEP-2 (signalés pour mémoire).
# Clé : (dossier de la racine, nom de la cible) ; repli par nom de cible pour une autre racine.
# Les fichiers et lignes cités ont été relus dans le code à la révision du rapport.
# Depuis MIG-7b, vq-rx (racine crates/rx) n'atteint plus ni vq-fast ni vq-phy par ses dépendances
# normales : il lit les états décodés par le trait DecodedStateView de vq-ff1 (crate de format),
# que vq-fast implémente ; vq-fast n'est plus qu'une dépendance de développement de vq-rx (DEP-5).
# La façade vorqalux-rx (racine crates/vorqalux-rx, MIG-1a) a ses propres motifs depuis MIG-9e
# (IND-I1-21) : réexports de réception et runtime descendu à MIG-7a ; étapes qui ont changé ces
# liens : MIG-2 (contrats d'image dans vq-frame, dépendance directe de la façade), MIG-4 (format
# FF1 dans vq-ff1), MIG-5 (format P0 dans vq-p0), MIG-7 (runtime de réception dans la façade).
FORMAT_ADMIS = ("vq-fast réexporte le format et le rendu FF1 de vq-ff1 (crate de format admise, "
                "sortie à MIG-4) ; vq-phy réexporte le format et le modulateur P0 de vq-p0 (crate "
                "de format admise, sortie à MIG-5)")
ADMIS_DEP2 = {
    ("crates/ffi", "vq-fast"): "admis par DEP-2 : runtime de réception FF1 (dans vorqalux-rx "
        "depuis MIG-7a), Ff1Realtime importé par crates/vorqalux-rx/src/runtime/fast/mod.rs l. 75, "
        "StateDecoded par crates/vorqalux-rx/src/runtime/fast/ingest.rs l. 30",
    ("crates/ffi", "vq-phy"): "admis par DEP-2 : réception P0 du runtime (dans vorqalux-rx depuis "
        "MIG-7a), Demodulator importé par crates/vorqalux-rx/src/runtime/mod.rs l. 47",
    ("crates/vorqalux-rx", "vq-fast"): "admis par DEP-2 : réception FF1 de la façade, module ff1 "
        "(récepteur hors ligne, bandeau, états décodés : crates/vorqalux-rx/src/lib.rs l. 181 ; "
        "pipeline temps réel : l. 194) et runtime descendu à MIG-7a (Ff1Realtime importé par "
        "crates/vorqalux-rx/src/runtime/fast/mod.rs l. 75, StateDecoded par "
        "crates/vorqalux-rx/src/runtime/fast/ingest.rs l. 30)",
    ("crates/vorqalux-rx", "vq-phy"): "admis par DEP-2 : réception P0 de la façade, module p0 "
        "(démodulateur : crates/vorqalux-rx/src/lib.rs l. 150) et runtime descendu à MIG-7a "
        "(Demodulator importé par crates/vorqalux-rx/src/runtime/mod.rs l. 47) ; contrats d'image "
        "dans vq-frame depuis MIG-2, dépendance directe de la façade",
    "vq-fast": "admis par DEP-2 : réception FF1",
    "vq-phy": "admis par DEP-2 : réception P0",
}

# Arêtes coupées par une étape du plan, par règle (clé : dossier source, dossier cible).
LEVEES_ARETES = {
    "DEP-1": {
        # Aucune arête en attente. Coupées à MIG-4 : vq-sched → vq-fast et vorqalux-tx → vq-fast
        # (ils dépendent de vq-ff1, format et rendu FF1). Coupées à MIG-5 : vq-sched → vq-phy,
        # vorqalux-tx → vq-phy et vq-ff1 → vq-phy (ils dépendent de vq-p0, format et modulateur
        # P0, motifs ArUco). Une arête interdite nouvelle reste une violation sans levée.
    },
}

# DEP-4 : traitement par application. `levee` : étape du plan qui supprime les arêtes (None :
# aucune, OUVERT). `reexamen` : échéance de réexamen d'une dérogation, qui n'est pas une levée.
LEVEES_DEP4 = {
    # apps/desktop : plus aucune arête vers les couches 1 et 2 depuis MIG-8d (2026-12-11) : ses
    # imports passent par les façades vorqalux-tx et vorqalux-rx (auto-test, A15 voie 1) ; vq-fast
    # et vq-sched ne sont plus que des dépendances de développement (DEP-5). Une arête nouvelle
    # serait une violation sans levée.
    # apps/cli : plus de dérogation depuis le 2026-12-11, outil de recherche hors DEP-4
    # (OUTILS_RECHERCHE).
}
# Remarques complémentaires sur une arête précise (fait relu dans le code).
REMARQUES_DEP4 = {
    # Les arêtes apps/desktop → vq-ff1 et → vq-p0 (ajoutées à MIG-8b pour le seul runtime) ont
    # quitté l'application avec lui à MIG-8c. L'arête apps/desktop → vq-phy (démodulateur de
    # l'auto-test, selftest.rs) a disparu à MIG-8d : la démodulation passe par vorqalux-rx (A15,
    # voie 1) ; l'arête vers vq-wire (couche 0, remarque) aussi : PacketType vient de la façade.
}
# Classes des modules de apps/desktop (SDK_ARCHITECTURE.md § 4, l. 193-195 au 2026-12-13 ; audit
# d'architecture § 4) : ce que devient chaque fichier dans le plan.
CLASSES_MODULES = {
    "apps/desktop": {
        # Runtime d'émission (fast_prod, fast_present, cadence, emission, txlog, fast_log,
        # fast_offscreen, offscreen, prepare, fast_settings) : descendu dans vorqalux-tx à MIG-8c
        # (crates/vorqalux-tx/src/runtime), il n'est plus dans l'application.
        # Scission MIG-8a faite le 2026-12-11 : les types de réglage sans clap sont dans
        # fast_settings (runtime) ; fast_args ne garde que l'analyse de la ligne de commande.
        "fast_args": "interface (analyse CLI ; types de réglage sortis à MIG-8a)",
        # MIG-8d (2026-12-11) : imports passés par la façade, scission non faite (non requise par
        # DEP-4 ; broadcast et fast_window portent les boucles de présentation).
        **{m: "mixte (scission non faite à MIG-8d)" for m in (
            "broadcast", "fast_window", "layout")},
        **{m: "interface (reste dans l'application)" for m in (
            "app", "gui", "control", "overlay", "displays", "gpu", "fast_gpu", "win32",
            "selftest", "main")},
    },
}

# DEP-3 : dérogations datées (SDK_ARCHITECTURE.md § 5). Celles du rendu FF1 de vq-ff1
# (render.rs : horloge, rayon ; Cargo.toml : dépendance rayon) sont levées depuis MIG-9a par les
# features `timing` et `rayon` (zones exclues ci-dessous, dépendance rayon facultative).
# Celle de vq-content::prepare (thread::scope) est levée depuis MIG-9b par la feature `threads`.
# Les violations de vq-phy et vq-fast (horloge, rayon, fils du pipeline temps réel) sont levées
# depuis MIG-9d par les features `timing`, `rayon` et `threads` (chronomètre privé par crate,
# module `ff1::realtime` sous `threads`) ; celles de vq-rx (fils, fs) depuis MIG-9c par les
# features `fs` (trait Storage, FsStorage) et `threads` (fils de décodage) : DEP-3 ne liste plus
# aucune violation et entre dans le contrôle strict de tools/ci.sh.
DEROGATIONS_DEP3 = ()
# Features qui admettent fil, horloge, fichiers ou rayon (A10, SDK_ARCHITECTURE.md § 20) ; `png`
# (MIG-9a, vq-frame) lit des fichiers PNG (ReplaySource) : admise au même titre que `fs`.
FEATURES_DEP3 = ("fs", "threads", "timing", "rayon", "png")
MOTIFS_DEP3 = {
    "fils": re.compile(r"\bstd::thread\b|(?<![\w:])thread::(?:spawn|scope|Builder|sleep|"
                       r"available_parallelism|current|park|yield_now)\b"),
    "horloge": re.compile(r"\b(?:Instant|SystemTime)::now\b"),
    "fs": re.compile(r"\bstd::fs\b|(?<![\w:])fs::\w+|\b(?:File|OpenOptions)::\w+"),
    "rayon": re.compile(r"\brayon::|\.(?:par_iter|par_iter_mut|into_par_iter|par_chunks|"
                        r"par_chunks_mut|par_chunks_exact|par_bridge|par_extend|par_windows|"
                        r"par_sort\w*)\b|\bThreadPoolBuilder\b"),
}
DEPS_DEP3 = ("rayon",)


class ErreurEntree(Exception):
    pass


# ---------------------------------------------------------------------------------------------
# Lecture du workspace


def sha256_fichier(chemin):
    with open(chemin, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def lire_toml(chemin):
    try:
        with open(chemin, "rb") as f:
            return tomllib.load(f)
    except (OSError, tomllib.TOMLDecodeError) as e:
        raise ErreurEntree(f"{chemin} illisible : {e}") from e


def relatif(racine, chemin):
    return Path(os.path.relpath(chemin, racine)).as_posix()


def membres_workspace(racine, ws):
    dossiers = []
    exclus = {os.path.normpath(racine / e) for e in ws.get("exclude", [])}
    for motif in ws.get("members", []):
        if any(c in motif for c in "*?["):
            candidats = sorted(racine.glob(motif))
        else:
            candidats = [racine / motif]
        for c in candidats:
            if (c / "Cargo.toml").is_file() and os.path.normpath(c) not in exclus:
                dossiers.append(relatif(racine, c))
    return sorted(set(dossiers))


def iter_deps(manifeste):
    """Rend (genre, cible_cfg, clé, spécification) pour toutes les tables de dépendances."""
    tables = (("normal", "dependencies"), ("dev", "dev-dependencies"),
              ("build", "build-dependencies"))
    for genre, cle in tables:
        for nom, spec in sorted(manifeste.get(cle, {}).items()):
            yield genre, None, nom, spec
    for cfg, table in sorted(manifeste.get("target", {}).items()):
        for genre, cle in tables:
            for nom, spec in sorted(table.get(cle, {}).items()):
                yield genre, cfg, nom, spec


def features_activant(manifeste, dep):
    """Features qui activent directement la dépendance facultative `dep` : celles qui citent
    `dep:x`, `x/…` ou `x?/…`, et la feature implicite `x` si aucune ne cite `dep:x`. Une mention
    nue `x` (par exemple dans `default`) désigne la feature `x`, pas la dépendance."""
    features = manifeste.get("features", {})
    res = {f for f, liste in features.items()
           if any(e == f"dep:{dep}" or ("/" in e and e.split("/")[0].rstrip("?") == dep)
                  for e in liste)}
    if not any(f"dep:{dep}" in liste for liste in features.values()):
        res.add(dep)
    return sorted(res)


def features_actives_par_defaut(manifeste):
    """Dépendances optionnelles activées par la feature `default` (expansion simple)."""
    features = manifeste.get("features", {})
    actives, a_voir, vues = set(), list(features.get("default", [])), set()
    while a_voir:
        f = a_voir.pop()
        if f in vues:
            continue
        vues.add(f)
        if f.startswith("dep:"):
            actives.add(f[4:])
        elif "/" in f:
            dep, _, _ = f.partition("/")
            if not dep.endswith("?"):
                actives.add(dep)
        elif f in features:
            a_voir.extend(features[f])
        else:
            actives.add(f)
    return actives


def lire_workspace(racine):
    racine_toml = lire_toml(racine / "Cargo.toml")
    ws = racine_toml.get("workspace")
    if ws is None:
        raise ErreurEntree("Cargo.toml racine sans section [workspace]")
    ws_deps = ws.get("dependencies", {})
    dossiers = membres_workspace(racine, ws)
    dossiers += [d for d in HORS_WORKSPACE if (racine / d / "Cargo.toml").is_file() and d not in dossiers]
    paquets, manifestes = {}, {"Cargo.toml": sha256_fichier(racine / "Cargo.toml")}
    for d in dossiers:
        chemin = racine / d / "Cargo.toml"
        m = lire_toml(chemin)
        manifestes[f"{d}/Cargo.toml"] = sha256_fichier(chemin)
        nom = m.get("package", {}).get("name")
        if not nom:
            raise ErreurEntree(f"{d}/Cargo.toml sans [package] name")
        paquets[d] = {"dossier": d, "nom": nom, "manifeste": m,
                      "features": sorted(m.get("features", {}).keys())}
    aretes, externes, hors_ws = [], [], []
    for d, p in paquets.items():
        m = p["manifeste"]
        defaut = features_actives_par_defaut(m)
        for genre, cfg, cle, spec in iter_deps(m):
            if isinstance(spec, str):
                spec = {"version": spec}
            base_dir = racine / d
            if spec.get("workspace") is True:
                wspec = ws_deps.get(cle, {})
                if isinstance(wspec, str):
                    wspec = {"version": wspec}
                spec = {**wspec, **{k: v for k, v in spec.items() if k != "workspace"}}
                if "path" in wspec:
                    base_dir = racine
            nom_dep = spec.get("package", cle)
            optionnelle = bool(spec.get("optional", False))
            active = (not optionnelle) or cle in defaut
            info = {"de": d, "genre": genre, "cfg": cfg, "nom": nom_dep,
                    "optionnelle": optionnelle, "active_sans_features": active}
            if "path" in spec:
                cible = relatif(racine, os.path.normpath(base_dir / spec["path"]))
                if cible in paquets:
                    aretes.append({**info, "vers": cible})
                else:
                    hors_ws.append({**info, "chemin": cible})
            else:
                externes.append(info)
    return {"paquets": paquets, "aretes": aretes, "externes": externes,
            "hors_workspace": hors_ws, "manifestes": manifestes}


def couche(paquet):
    if paquet["dossier"] in OUTILS_RECHERCHE:
        return "outil"
    if est_couche5(paquet["dossier"]):
        return "5"
    return COUCHES.get(paquet["nom"], "inconnue")


def graphe(ws, genres=("normal",)):
    g = {d: set() for d in ws["paquets"]}
    for a in ws["aretes"]:
        if a["genre"] in genres and a["active_sans_features"]:
            g[a["de"]].add(a["vers"])
    return {d: sorted(v) for d, v in g.items()}


def chemins_simples(g, depart, arrivee):
    res, pile = [], [(depart, [depart])]
    while pile:
        noeud, chemin = pile.pop()
        for s in g.get(noeud, []):
            if s in chemin:
                continue
            if s == arrivee:
                res.append(chemin + [s])
            else:
                pile.append((s, chemin + [s]))
    return sorted(res, key=lambda c: (len(c), c))


def fermeture(g, depart):
    vus, pile = set(), [depart]
    while pile:
        n = pile.pop()
        for s in g.get(n, []):
            if s not in vus:
                vus.add(s)
                pile.append(s)
    return vus


# ---------------------------------------------------------------------------------------------
# DEP-1 et DEP-2


def est_facade(regle, dossier, nom):
    if regle == "DEP-1":
        return nom == "vorqalux-tx" and not est_couche5(dossier)
    return nom == "vorqalux-rx" and not est_couche5(dossier)


def racines_effectives(ws, regle):
    """Racines retenues et racines de substitution écartées (condition `si_nom` non remplie)."""
    paquets = ws["paquets"]
    res, ecartees = [], []
    facades = sorted(d for d, p in paquets.items() if est_facade(regle, d, p["nom"]))
    for r in RACINES:
        if r["regle"] != regle or r["dossier"] not in paquets:
            continue
        nom = paquets[r["dossier"]]["nom"]
        if r["si_nom"]:
            facade_du_nom = [d for d in facades if paquets[d]["nom"] == r["si_nom"]]
            if nom != r["si_nom"] or facade_du_nom:
                ecartees.append({"dossier": r["dossier"], "nom": nom, "role": r["role"],
                                 "motif": f"condition non remplie : paquet nommé {nom}"
                                          + (f", façade {r['si_nom']} présente "
                                             f"({', '.join(facade_du_nom)})"
                                             if facade_du_nom else "")
                                          + f" ; racine retenue seulement si le paquet s'appelle "
                                            f"{r['si_nom']} sans façade de ce nom"})
                continue
        res.append({**r, "nature": "substitution", "nom": nom})
    for d in facades:
        res.append({"regle": regle, "role": "émission" if regle == "DEP-1" else "réception",
                    "dossier": d, "si_nom": None, "sortie": None, "nature": "façade",
                    "nom": paquets[d]["nom"],
                    "motif": "bibliothèque publique de l'architecture cible"})
    return res, ecartees


def est_interdit(ws, regle, dossier):
    return (ws["paquets"][dossier]["nom"] in INTERDITS_NOMS[regle]
            or dossier in INTERDITS_DOSSIERS[regle])


def leves_chemin(regle, chemin):
    leves = []
    table = LEVEES_ARETES.get(regle, {})
    for a, b in zip(chemin, chemin[1:]):
        if (a, b) in table:
            etape, motif = table[(a, b)]
            leves.append({"etape": etape, "par": f"arête {a} → {b} : {motif}"})
    return sorted(leves, key=lambda x: (ETAPES.index(x["etape"]), x["par"]))


def condition_levee(listes):
    """Formule « (A ou B) et (C) » : chaque chemin est levé par l'une de ses étapes."""
    if any(not l for l in listes):
        return None
    ensembles = sorted({tuple(sorted(set(l), key=ETAPES.index)) for l in listes},
                       key=lambda e: (len(e), [ETAPES.index(x) for x in e]))
    minimaux = [e for e in ensembles if not any(set(f) < set(e) for f in ensembles)]
    return " et ".join("(" + " ou ".join(e) + ")" for e in minimaux)


def noms(ws, chemin):
    return [ws["paquets"][d]["nom"] for d in chemin]


def evaluer_dep12(ws, regle):
    g = graphe(ws)
    gdev = graphe(ws, ("dev",))
    constats = []
    racines, ecartees = racines_effectives(ws, regle)
    for r in racines:
        ferm = fermeture(g, r["dossier"])
        for cible in sorted(ferm):
            nom_cible = ws["paquets"][cible]["nom"]
            interdit = est_interdit(ws, regle, cible)
            motif_admis = ADMIS_DEP2.get((r["dossier"], nom_cible)) or ADMIS_DEP2.get(nom_cible)
            admis = regle == "DEP-2" and motif_admis is not None
            if not (interdit or admis):
                continue
            chemins = chemins_simples(g, r["dossier"], cible)
            details = []
            for c in chemins:
                details.append({"chemin": noms(ws, c), "dossiers": c,
                                "leve_par": leves_chemin(regle, c) if interdit else []})
            constat = {"regle": regle, "racine": r["nom"], "racine_dossier": r["dossier"],
                       "cible": nom_cible, "cible_dossier": cible, "chemins": details}
            if interdit:
                cond = condition_levee([[x["etape"] for x in d["leve_par"]] for d in details])
                constat.update({"statut": "violation",
                                "levee_complete": cond or "aucune étape du plan : OUVERT"})
                if r.get("sortie"):
                    constat["sortie_du_perimetre"] = {
                        "etape": r["sortie"], "note": NOTE_SORTIE.get(r["dossier"], "")}
            else:
                note = motif_admis
                if nom_cible in ("vq-fast", "vq-phy"):
                    note += " ; " + FORMAT_ADMIS
                constat.update({"statut": "admis", "note": note})
            constats.append(constat)
        # DEP-5 : croisements par les seules dépendances de développement de la racine.
        par_dev = {}
        for dev in gdev.get(r["dossier"], []):
            for cible in sorted({dev} | fermeture(g, dev)):
                if not est_interdit(ws, regle, cible) or cible in ferm:
                    continue
                suites = [[dev]] if cible == dev else chemins_simples(g, dev, cible)
                par_dev.setdefault(cible, []).extend([r["dossier"]] + s for s in suites)
        for cible, chemins in sorted(par_dev.items()):
            chemins.sort(key=lambda c: (len(c), c))
            constats.append({
                "regle": regle, "racine": r["nom"], "racine_dossier": r["dossier"],
                "cible": ws["paquets"][cible]["nom"], "cible_dossier": cible,
                "statut": "admis-DEP-5",
                "note": "atteint seulement par une dépendance de développement de la racine",
                "chemins": [{"chemin": [r["nom"] + " [dev]"] + noms(ws, c[1:]),
                             "dossiers": c, "leve_par": []} for c in chemins]})
    constats.sort(key=lambda c: (c["racine_dossier"], c["statut"], c["cible_dossier"]))
    return {"racines": [{"nom": r["nom"], "dossier": r["dossier"], "role": r["role"],
                         "nature": r["nature"], "motif": r["motif"],
                         "condition_nom": r["si_nom"], "sortie_prevue": r["sortie"]}
                        for r in racines],
            "racines_ecartees": ecartees,
            "constats": constats}


# ---------------------------------------------------------------------------------------------
# DEP-4


def evaluer_dep4(ws):
    paquets, constats = ws["paquets"], []
    g = graphe(ws)
    apps = sorted(d for d in paquets if est_couche5(d) and d not in OUTILS_RECHERCHE)
    # Outils de recherche : hors du champ de la règle, listés pour mémoire (aucun constat).
    outils = [{"dossier": d, "nom": paquets[d]["nom"], "statut": "outil de recherche",
               "motif": OUTILS_RECHERCHE[d]} for d in sorted(OUTILS_RECHERCHE) if d in paquets]
    for app in apps:
        for cible in g[app]:
            p = paquets[cible]
            c = couche(p)
            base = {"regle": "DEP-4", "racine": paquets[app]["nom"], "racine_dossier": app,
                    "cible": p["nom"], "cible_dossier": cible, "couche_cible": c,
                    "chemins": [{"chemin": [paquets[app]["nom"], p["nom"]],
                                 "dossiers": [app, cible], "leve_par": []}]}
            if p["nom"] in ("vorqalux-tx", "vorqalux-rx") and not est_couche5(cible) \
                    or p["nom"].startswith("vorqalux-tx-"):
                continue
            if c in ("1", "2"):
                lev = LEVEES_DEP4.get(app) or {"statut": "violation", "levee": None,
                                               "reexamen": None, "note": ""}
                if lev["levee"]:
                    base["chemins"][0]["leve_par"] = [{"etape": lev["levee"],
                                                       "par": lev["note"]}]
                base.update({"statut": lev["statut"],
                             "levee_complete": f"({lev['levee']})" if lev["levee"]
                             else "aucune étape du plan : OUVERT"})
                if lev["reexamen"]:
                    base["reexamen"] = lev["reexamen"]
                notes = [x for x in (lev["note"], REMARQUES_DEP4.get((app, cible))) if x]
                if notes:
                    base["note"] = " ; ".join(notes)
                base["imports"] = imports_directs(ws, app, p["nom"])
            else:
                base.update({"statut": "remarque",
                             "note": f"couche {c} : hors de la liste blanche du critère de "
                                     "vérification (vorqalux-tx, vorqalux-rx, aides de rendu), "
                                     "non interdite par l'énoncé (couches 1 et 2)"})
            constats.append(base)
    racine = ws["racine"]
    non_cargo = sorted(relatif(racine, d) for base in ("apps", "examples")
                       if (racine / base).is_dir() for d in (racine / base).iterdir()
                       if d.is_dir() and relatif(racine, d) not in paquets)
    constats.sort(key=lambda c: (c["racine_dossier"], c["statut"], c["cible_dossier"]))
    # Applications sans aucun constat : leurs dépendances internes normales ne vont qu'aux
    # façades vorqalux-tx et vorqalux-rx (ou à aucune crate interne).
    avec_constat = {c["racine_dossier"] for c in constats}
    conformes = [{"dossier": d, "nom": paquets[d]["nom"],
                  "dependances_internes": [paquets[c]["nom"] for c in g[d]]}
                 for d in apps if d not in avec_constat]
    return {"applications": apps, "hors_champ": outils, "non_controlees": non_cargo,
            "conformes": conformes, "constats": constats}


# ---------------------------------------------------------------------------------------------
# DEP-3 : lecture textuelle des sources


RE_BRUTE = re.compile(r'(?:br|r)(#*)"')
RE_ATTR_CFG = re.compile(r"#\s*(!?)\s*\[\s*cfg\s*\(")
RE_MOD_DECL = re.compile(r"\s*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(\w+)\s*;")
# Champ de structure ou membre d'une initialisation : `nom: …` (pas `chemin::…`).
RE_CHAMP = re.compile(r"\s*(?:pub(?:\s*\([^)]*\))?\s+)?\w+\s*:(?!:)")
RE_ELSE = re.compile(r"\s*else\b")


def nettoyer(src):
    """Remplace commentaires, chaînes et caractères littéraux par des espaces (lignes gardées)."""
    out, i, n = list(src), 0, len(src)

    def blanc(a, b):
        for k in range(a, min(b, n)):
            if out[k] != "\n":
                out[k] = " "

    while i < n:
        c = src[i]
        if c == "/" and src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            blanc(i, j)
            i = j
            continue
        if c == "/" and src.startswith("/*", i):
            prof, j = 1, i + 2
            while j < n and prof:
                if src.startswith("/*", j):
                    prof, j = prof + 1, j + 2
                elif src.startswith("*/", j):
                    prof, j = prof - 1, j + 2
                else:
                    j += 1
            blanc(i, j)
            i = j
            continue
        if c in "rb" and (i == 0 or not (src[i - 1].isalnum() or src[i - 1] == "_")):
            m = RE_BRUTE.match(src, i)
            if m:
                fin = '"' + m.group(1)
                j = src.find(fin, m.end())
                j = n if j < 0 else j + len(fin)
                blanc(i, j)
                i = j
                continue
        if c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            j = min(j + 1, n)
            blanc(i, j)
            i = j
            continue
        if c == "'":
            if i + 1 < n and src[i + 1] == "\\":
                j = src.find("'", i + 3)
                j = n if j < 0 else j + 1
                blanc(i, j)
                i = j
                continue
            if i + 2 < n and src[i + 2] == "'":
                blanc(i, i + 3)
                i += 3
                continue
        i += 1
    return "".join(out)


def apparier(texte, pos, ouvrant, fermant):
    prof = 0
    for j in range(pos, len(texte)):
        if texte[j] == ouvrant:
            prof += 1
        elif texte[j] == fermant:
            prof -= 1
            if prof == 0:
                return j
    return len(texte) - 1


def classer_cfg(predicat):
    p = re.sub(r"\s+", "", predicat)
    if p == "test":
        return "test"
    m = re.fullmatch(r"all\((.*)\)", p)
    if m and "test" in m.group(1).split(","):
        return "test"
    m = re.fullmatch(r'feature="(\w+)"', p)
    if m and m.group(1) in FEATURES_DEP3:
        return "feature:" + m.group(1)
    return None


def zones_exclues(propre, texte=None):
    """Éléments sous `#[cfg(test)]` ou sous une feature admise ; modules externes associés.

    `texte` : source d'origine, mêmes positions que `propre` ; le prédicat y est lu, parce que
    le nettoyage blanchit les littéraux (`feature = "rayon"` deviendrait `feature =`). Fin d'un
    élément : `;` ou bloc `{...}` (suivi de ses `else`) au niveau 0, `,` pour un champ ou un
    membre d'initialisation (`nom: type,`, chevrons comptés), ou la fermeture du conteneur.
    """
    texte = propre if texte is None else texte
    zones, modules = [], []
    for m in RE_ATTR_CFG.finditer(propre):
        p = m.end() - 1
        fin_pred = apparier(propre, p, "(", ")")
        motif = classer_cfg(texte[p + 1:fin_pred])
        if motif is None:
            continue
        if m.group(1) == "!":
            zones.append((0, len(propre), motif))
            continue
        j = propre.find("]", fin_pred) + 1
        while True:
            while j < len(propre) and propre[j].isspace():
                j += 1
            if propre.startswith("#", j):
                b = propre.find("[", j)
                j = apparier(propre, b, "[", "]") + 1
                continue
            break
        debut, prof, chevrons = j, 0, 0
        champ = RE_CHAMP.match(propre, debut) is not None
        while j < len(propre):
            ch = propre[j]
            if ch in "([":
                prof += 1
            elif ch in ")]":
                if prof == 0:
                    break
                prof -= 1
            elif ch == "}" and prof == 0:
                break
            elif champ and ch == "<":
                chevrons += 1
            elif champ and ch == ">" and propre[j - 1] != "-":
                chevrons -= 1
            elif champ and ch == "," and prof == 0 and chevrons <= 0:
                j += 1
                break
            elif ch == "{" and prof == 0:
                j = apparier(propre, j, "{", "}") + 1
                suite = RE_ELSE.match(propre, j)
                if suite:
                    j = suite.end()
                    continue
                break
            elif ch == ";" and prof == 0:
                j += 1
                break
            j += 1
        decl = RE_MOD_DECL.match(propre, debut)
        if decl and decl.end() <= j:
            modules.append((decl.group(1), motif))
        zones.append((m.start(), j, motif))
    return zones, modules


def fichiers_de_module(fichier, nom):
    base = fichier.parent if fichier.name in ("lib.rs", "main.rs", "mod.rs") \
        else fichier.parent / fichier.stem
    return base / f"{nom}.rs", base / nom


def lire_sources(racine, dossier):
    """Fichiers `src/**/*.rs` d'un paquet, nettoyés, avec zones et motif d'exclusion du fichier.

    Rend une liste de dictionnaires (fichier, rel, brut, propre, zones, motif_fichier, debuts).
    """
    src = racine / dossier / "src"
    fichiers = sorted(src.rglob("*.rs")) if src.is_dir() else []
    lus, exclus_fichiers, exclus_dossiers = [], {}, []
    for f in fichiers:
        brut = f.read_bytes()
        texte = brut.decode("utf-8")
        propre = nettoyer(texte)
        zones, modules = zones_exclues(propre, texte)
        lus.append({"fichier": f, "rel": relatif(racine, f), "brut": brut, "propre": propre,
                    "zones": zones})
        for mod, motif in modules:
            fichier_mod, dossier_mod = fichiers_de_module(f, mod)
            exclus_fichiers[fichier_mod] = motif
            exclus_fichiers[dossier_mod / "mod.rs"] = motif
            exclus_dossiers.append((dossier_mod, motif))
    for x in lus:
        motif_fichier = exclus_fichiers.get(x["fichier"])
        for dm, motif in exclus_dossiers:
            if dm in x["fichier"].parents:
                motif_fichier = motif
        x["motif_fichier"] = motif_fichier
        x["debuts"] = [0] + [k + 1 for k, ch in enumerate(x["propre"]) if ch == "\n"]
    return lus


def motif_exclusion(src, pos):
    return src["motif_fichier"] or next(
        (z[2] for z in src["zones"] if z[0] <= pos < z[1]), None)


def imports_directs(ws, app, nom_cible):
    """Fichiers de l'application qui nomment la crate hors code de test (première ligne, nombre
    de lignes), avec la classe du module dans le plan (CLASSES_MODULES)."""
    cache = ws.setdefault("_sources", {})
    if app not in cache:
        cache[app] = lire_sources(ws["racine"], app)
    rx = re.compile(r"\b" + re.escape(nom_cible.replace("-", "_")) + r"::")
    classes = CLASSES_MODULES.get(app, {})
    res = []
    for src in cache[app]:
        lignes = sorted({bisect.bisect_right(src["debuts"], m.start())
                         for m in rx.finditer(src["propre"])
                         if not motif_exclusion(src, m.start())})
        if not lignes:
            continue
        module = Path(src["rel"]).stem
        entree = {"fichier": src["rel"], "premiere_ligne": lignes[0], "lignes": len(lignes)}
        if classes:
            entree["classe"] = classes.get(module, "non classé")
        res.append(entree)
    return sorted(res, key=lambda x: x["fichier"])


def evaluer_dep3(ws):
    racine, paquets = ws["racine"], ws["paquets"]
    cibles = sorted(d for d, p in paquets.items() if couche(p) in ("0", "1", "2"))
    constats, empreintes, compte_fichiers = [], [], 0
    for d in cibles:
        nom = paquets[d]["nom"]
        sources = lire_sources(racine, d)
        compte_fichiers += len(sources)
        groupes = {}
        for src in sources:
            empreintes.append(f"{src['rel']} {hashlib.sha256(src['brut']).hexdigest()}")
            rel = src["rel"]
            for cat, rx in MOTIFS_DEP3.items():
                par_ligne = {}
                for m in rx.finditer(src["propre"]):
                    ligne = bisect.bisect_right(src["debuts"], m.start())
                    if ligne in par_ligne:
                        par_ligne[ligne]["correspondances"] += 1
                        continue
                    occ = {"fichier": rel, "ligne": ligne, "texte": m.group(0),
                           "correspondances": 1}
                    par_ligne[ligne] = occ
                    motif = motif_exclusion(src, m.start())
                    if motif:
                        groupes.setdefault((cat, "exclu", motif), []).append(occ)
                        continue
                    der = next((x for x in DEROGATIONS_DEP3
                                if x["fichier"] == rel and cat in x["categories"]), None)
                    cle = (cat, "dérogation" if der else "violation", der["motif"] if der else "")
                    groupes.setdefault(cle, []).append(occ)
        for (cat, statut, motif), occ in sorted(groupes.items()):
            occ.sort(key=lambda o: (o["fichier"], o["ligne"]))
            c = {"regle": "DEP-3", "racine": nom, "racine_dossier": d, "categorie": cat,
                 "statut": statut if statut != "exclu" else "exclu-" + motif,
                 "nombre": len(occ),
                 "correspondances": sum(o["correspondances"] for o in occ),
                 "occurrences": occ}
            if statut in ("violation", "dérogation"):
                c["levee_complete"] = "(MIG-9)"
                c["note"] = motif or ("features fs, threads, timing, rayon et horloge injectée "
                                      "(MIG-9)")
            constats.append(c)
        for a in ws["externes"]:
            if a["de"] == d and a["genre"] == "normal" and a["nom"] in DEPS_DEP3:
                # Dépendance facultative nommée par les seules features admises : exclue
                # (comme une zone `#[cfg(feature = …)]` des sources).
                activant = features_activant(paquets[d]["manifeste"], a["nom"]) \
                    if a["optionnelle"] else []
                admise = bool(activant) and all(f in FEATURES_DEP3 for f in activant)
                if not admise and not a["active_sans_features"]:
                    continue
                lignes = (racine / d / "Cargo.toml").read_text(encoding="utf-8").splitlines()
                ligne = next((k for k, x in enumerate(lignes, 1)
                              if re.match(rf"\s*{re.escape(a['nom'])}\s*=", x)), 0)
                categorie = "dépendance " + a["nom"]
                occ = [{"fichier": f"{d}/Cargo.toml", "ligne": ligne, "correspondances": 1,
                        "texte": a["nom"] + (f" (cfg {a['cfg']})" if a["cfg"] else "")}]
                if admise:
                    constats.append({
                        "regle": "DEP-3", "racine": nom, "racine_dossier": d,
                        "categorie": categorie,
                        "statut": "exclu-" + ",".join("feature:" + f for f in activant),
                        "nombre": 1, "correspondances": 1, "occurrences": occ})
                    continue
                der = next((x for x in DEROGATIONS_DEP3
                            if x["fichier"] == f"{d}/Cargo.toml"
                            and categorie in x["categories"]), None)
                constats.append({
                    "regle": "DEP-3", "racine": nom, "racine_dossier": d,
                    "categorie": categorie, "statut": "dérogation" if der else "violation",
                    "nombre": 1, "correspondances": 1,
                    "occurrences": [{"fichier": f"{d}/Cargo.toml", "ligne": ligne,
                                     "correspondances": 1,
                                     "texte": a["nom"] + (f" (cfg {a['cfg']})" if a["cfg"]
                                                          else "")}],
                    "levee_complete": "(MIG-9)",
                    "note": der["motif"] if der else
                    "dépendance normale non optionnelle ; feature rayon à MIG-9"})
    constats.sort(key=lambda c: (c["racine_dossier"], c["categorie"], c["statut"]))
    empreintes.sort()
    return {"paquets": [paquets[d]["nom"] for d in cibles],
            "sources": {"fichiers": compte_fichiers,
                        "sha256": hashlib.sha256("\n".join(empreintes).encode()).hexdigest()},
            "constats": constats}


# ---------------------------------------------------------------------------------------------
# DEP-5, Cargo.lock, cargo tree


def evaluer_dep5(ws):
    p = ws["paquets"]
    res = []
    for a in ws["aretes"]:
        if a["genre"] != "normal":
            res.append({"de": p[a["de"]]["nom"], "vers": p[a["vers"]]["nom"],
                        "genre": a["genre"]})
    return sorted(res, key=lambda x: (x["genre"], x["de"], x["vers"]))


def controle_lock(racine, ws):
    chemin = racine / "Cargo.lock"
    if not chemin.is_file():
        return {"present": False}
    lock = lire_toml(chemin)
    internes = {p["nom"] for d, p in ws["paquets"].items() if d not in HORS_WORKSPACE}
    dans_lock = {}
    for pk in lock.get("package", []):
        if "source" not in pk and pk["name"] in internes:
            dans_lock[pk["name"]] = sorted({x.split()[0] for x in pk.get("dependencies", [])
                                            if x.split()[0] in internes})
    attendu = {}
    for a in ws["aretes"]:
        if a["de"] in HORS_WORKSPACE:
            continue
        attendu.setdefault(ws["paquets"][a["de"]]["nom"], set()).add(
            ws["paquets"][a["vers"]]["nom"])
    ecarts = []
    for nom in sorted(internes):
        a, b = sorted(attendu.get(nom, set())), dans_lock.get(nom)
        if b is None:
            ecarts.append({"paquet": nom, "ecart": "absent du Cargo.lock"})
        elif a != b:
            ecarts.append({"paquet": nom, "cargo_toml": a, "cargo_lock": b})
    return {"present": True, "sha256": sha256_fichier(chemin), "version": lock.get("version"),
            "ecarts": ecarts}


RE_LIGNE_TREE = re.compile(r"^(\d+)(\S+) v(\S+)(.*)$")
RE_ENTETE_TREE = re.compile(r"^# (commande|version_cargo) : (.*)$")


def chemin_norme(chemin):
    """Chemin comparable sur tout système : séparateurs `/`, casse et `..` normalisés."""
    return os.path.normcase(os.path.normpath(str(chemin).replace("\\", "/")))


def analyser_cargo_tree(texte, racine, ws):
    racine_n = chemin_norme(racine)
    par_chemin = {chemin_norme(racine / d): d for d in ws["paquets"]}
    aretes, pile = set(), {}
    for ligne in texte.splitlines():
        m = RE_LIGNE_TREE.match(ligne.strip())
        if not m:
            continue
        prof = int(m.group(1))
        dossier = None
        for groupe in re.findall(r"\(([^()]*)\)", m.group(4)):
            if groupe not in ("*", "proc-macro") and (":" in groupe or "/" in groupe
                                                     or "\\" in groupe):
                cle = chemin_norme(groupe)
                dossier = par_chemin.get(cle)
                if dossier is None and cle.startswith(racine_n):
                    dossier = "hors-workspace:" + relatif(racine, groupe.replace("\\", "/"))
        noeud = dossier or "externe:" + m.group(2)
        pile[prof] = noeud
        if prof > 0 and not noeud.startswith("externe:"):
            parent = pile.get(prof - 1, "")
            if parent and not parent.startswith("externe:"):
                aretes.add((parent, noeud))
    return aretes


def verifier_racine_git(racine):
    """cargo ne se lance qu'à la racine du dépôt git, dont le Cargo.lock est suivi par git."""
    def git(*a):
        try:
            return subprocess.run(["git", "-C", str(racine), *a], capture_output=True,
                                  text=True, encoding="utf-8", errors="replace")
        except OSError as e:
            raise ErreurEntree(f"git introuvable : {e}") from e
    r = git("rev-parse", "--show-toplevel")
    if r.returncode != 0:
        raise ErreurEntree("--racine n'est pas dans un dépôt git : cargo tree refusé")
    if chemin_norme(Path(r.stdout.strip()).resolve()) != chemin_norme(racine):
        raise ErreurEntree("--racine n'est pas la racine du dépôt git : cargo tree refusé")
    if not (racine / "Cargo.lock").is_file():
        raise ErreurEntree("pas de Cargo.lock à la racine : cargo tree refusé")
    if git("ls-files", "--error-unmatch", "Cargo.lock").returncode != 0:
        raise ErreurEntree("Cargo.lock de la racine non suivi par git : cargo tree refusé")


def confronter_cargo_tree(args, racine, ws):
    cmd = [args.cargo, "tree", "-e", "normal", "--offline", "--locked", "--target",
           args.cargo_tree_cible, "--workspace", "--prefix", "depth", "-f", "{p}"]
    lock = racine / "Cargo.lock"
    if args.cargo_tree_depuis:
        try:
            texte = Path(args.cargo_tree_depuis).read_text(encoding="utf-8")
        except OSError as e:
            raise ErreurEntree(f"sortie cargo tree illisible : {e}") from e
        texte = texte.replace("<racine>", racine.as_posix())
        origine = {"source": "fichier", "fichier": Path(args.cargo_tree_depuis).name,
                   "commande": None, "version_cargo": None}
        for ligne in texte.splitlines():
            m = RE_ENTETE_TREE.match(ligne)
            if m:
                origine[m.group(1)] = m.group(2).strip()
    else:
        verifier_racine_git(racine)
        avant = sha256_fichier(lock)
        try:
            r = subprocess.run(cmd, cwd=racine, capture_output=True, text=True,
                               encoding="utf-8", errors="replace")
        except OSError as e:
            raise ErreurEntree(f"cargo introuvable ({args.cargo}) : {e}") from e
        apres = sha256_fichier(lock)
        if r.returncode != 0:
            raise ErreurEntree("cargo tree en échec (code %d) : %s"
                               % (r.returncode, r.stderr.strip()[-2000:]))
        if avant != apres:
            raise ErreurEntree("le Cargo.lock a changé pendant cargo tree")
        texte = r.stdout
        try:
            v = subprocess.run([args.cargo, "--version"], cwd=racine, capture_output=True,
                               text=True, encoding="utf-8").stdout.strip()
        except OSError:
            v = "inconnue"
        origine = {"source": "commande", "commande": " ".join(
            c if c != "{p}" else '"{p}"' for c in ["cargo"] + cmd[1:]),
            "version_cargo": v, "cargo_lock_inchange": True}
        if args.cargo_tree_brut:
            brut = texte.replace("\r\n", "\n")
            for forme in sorted({str(racine), racine.as_posix()}, key=len, reverse=True):
                brut = brut.replace(forme, "<racine>")
            brut = re.sub(r"\(<racine>[^()]*\)", lambda m: m.group(0).replace("\\", "/"), brut)
            entete = (f"# commande : {origine['commande']}\n"
                      f"# version_cargo : {v}\n")
            with open(args.cargo_tree_brut, "w", encoding="utf-8", newline="\n") as f:
                f.write(entete + brut)
    tree = analyser_cargo_tree(texte, racine, ws)
    statique = {(d, v) for d, vs in graphe(ws).items() for v in vs if d not in HORS_WORKSPACE}
    p = ws["paquets"]

    def nommer(ens):
        return sorted(f"{p[a]['nom'] if a in p else a} → {p[b]['nom'] if b in p else b}"
                      for a, b in ens)
    return {**origine, "aretes_internes_cargo_tree": len(tree),
            "aretes_internes_cargo_toml": len(statique),
            "seulement_cargo_tree": nommer(tree - statique),
            "seulement_cargo_toml": nommer(statique - tree),
            "identiques": tree == statique}


# ---------------------------------------------------------------------------------------------
# Sorties


def bilan(regles):
    b = {"violation": 0, "dérogation": 0, "admis": 0, "remarque": 0}
    for r in regles.values():
        for c in r["constats"]:
            s = c["statut"]
            if s.startswith("admis"):
                b["admis"] += 1
            elif s in b:
                b[s] += 1
    return b


def construire(args, racine):
    ws = lire_workspace(racine)
    ws["racine"] = racine
    demandees = [r.strip() for r in args.regles.split(",") if r.strip()]
    inconnues = [r for r in demandees if r not in REGLES + REGLES_SANS_EFFET]
    if inconnues:
        raise ErreurEntree(f"règle inconnue : {', '.join(inconnues)}")
    choisies = [r for r in REGLES if r in demandees]
    if not choisies:
        raise ErreurEntree("aucune règle à évaluer (--regles vide ou DEP-5 seule ; DEP-5 "
                           "s'applique toujours à DEP-1 à DEP-4 et ne s'évalue pas seule)")
    regles = {}
    for r in REGLES:
        if r not in choisies:
            continue
        if r in ("DEP-1", "DEP-2"):
            res = evaluer_dep12(ws, r)
        elif r == "DEP-3":
            res = evaluer_dep3(ws)
        else:
            res = evaluer_dep4(ws)
        n = sum(1 for c in res["constats"] if c["statut"] == "violation")
        res["statut"] = "conforme" if n == 0 else "violations"
        res["violations"] = n
        regles[r] = res
    g = graphe(ws)
    paquets = []
    for d, p in sorted(ws["paquets"].items()):
        paquets.append({
            "nom": p["nom"], "dossier": d, "couche": couche(p), "features": p["features"],
            "deps_normales_internes": [ws["paquets"][v]["nom"] for v in g[d]],
            "deps_dev_internes": sorted(ws["paquets"][a["vers"]]["nom"] for a in ws["aretes"]
                                        if a["de"] == d and a["genre"] == "dev"),
            "deps_normales_externes": sorted({a["nom"] for a in ws["externes"]
                                              if a["de"] == d and a["genre"] == "normal"}),
        })
    doc = {
        "format": FORMAT,
        "mode": "strict" if args.strict else "rapport",
        "regles_evaluees": choisies,
        "source_du_graphe": "Cargo.toml (dépendances normales, toutes cibles, sans features)",
        "entrees": {"manifestes": dict(sorted(ws["manifestes"].items()))},
        "paquets": paquets,
        "dependances_hors_workspace": sorted(
            ({"de": ws["paquets"][a["de"]]["nom"], "chemin": a["chemin"], "genre": a["genre"]}
             for a in ws["hors_workspace"]), key=lambda x: (x["de"], x["chemin"])),
        "regles": regles,
        "dep5_aretes_non_normales": evaluer_dep5(ws),
        "cargo_lock": controle_lock(racine, ws),
        "cargo_tree": None,
    }
    if "DEP-3" in regles:
        doc["entrees"]["sources_dep3"] = regles["DEP-3"]["sources"]
    if args.cargo_tree or args.cargo_tree_depuis:
        doc["cargo_tree"] = confronter_cargo_tree(args, racine, ws)
    doc["bilan"] = bilan(regles)
    return doc


def texte_levee(chemin):
    if not chemin["leve_par"]:
        return ""
    return " ; levé par : " + " ou ".join(f"{x['etape']} ({x['par']})"
                                          for x in chemin["leve_par"])


def rendre_texte(doc):
    L = []
    L.append("Contrôle des règles de dépendance DEP-1 à DEP-5 (SDK_ARCHITECTURE.md § 5)")
    L.append(f"Format : {doc['format']} ; mode : {doc['mode']} ; règles : "
             f"{', '.join(doc['regles_evaluees'])}")
    L.append(f"Source du graphe : {doc['source_du_graphe']}")
    L.append("")
    L.append(f"Paquets du workspace ({len(doc['paquets'])}) et dépendances normales internes :")
    for p in doc["paquets"]:
        deps = ", ".join(p["deps_normales_internes"]) or "aucune"
        L.append(f"  {p['nom']} [{p['dossier']}, couche {p['couche']}] → {deps}")
    for r_id, r in doc["regles"].items():
        L.append("")
        n = {s: sum(1 for c in r["constats"] if c["statut"] == s)
             for s in ("violation", "dérogation", "remarque")}
        adm = sum(1 for c in r["constats"] if c["statut"].startswith("admis"))
        L.append(f"{r_id} : {r['statut']} ({n['violation']} violation(s), {n['dérogation']} "
                 f"dérogation(s), {adm} admis, {n['remarque']} remarque(s))")
        for rac in r.get("racines", []):
            ret = (f" ; sortie du périmètre prévue : {rac['sortie_prevue']}"
                   if rac["sortie_prevue"] else "")
            L.append(f"  racine {rac['nature']} ({rac['role']}) : {rac['nom']} "
                     f"[{rac['dossier']}] : {rac['motif']}{ret}")
        for rac in r.get("racines_ecartees", []):
            L.append(f"  racine écartée ({rac['role']}) : {rac['nom']} [{rac['dossier']}] : "
                     f"{rac['motif']}")
        if r_id == "DEP-3":
            s = r["sources"]
            L.append(f"  paquets : {', '.join(r['paquets'])} ; {s['fichiers']} fichiers src lus")
        if r_id == "DEP-4":
            for o in r["hors_champ"]:
                L.append(f"  hors du champ ({o['statut']}) : {o['nom']} [{o['dossier']}] : "
                         f"{o['motif']}")
        if r_id == "DEP-4":
            for o in r["conformes"]:
                deps = ", ".join(o["dependances_internes"]) or "aucune crate interne"
                L.append(f"  conforme : {o['nom']} [{o['dossier']}] → {deps}")
        if r_id == "DEP-4" and r["non_controlees"]:
            L.append(f"  non contrôlées (hors Cargo) : {', '.join(r['non_controlees'])}")
        for c in r["constats"]:
            if r_id == "DEP-3":
                lieux = ", ".join(f"{o['fichier']}:{o['ligne']}" for o in c["occurrences"][:6])
                plus = f" (+{c['nombre'] - 6})" if c["nombre"] > 6 else ""
                fin = f" ; levée : {c['levee_complete']}" if "levee_complete" in c else ""
                L.append(f"  [{c['statut']}] {c['racine']} {c['categorie']} : {c['nombre']} "
                         f"ligne(s), {c['correspondances']} correspondance(s){fin}")
                L.append(f"      {lieux}{plus}")
                if c.get("note") and c["statut"] == "dérogation":
                    L.append(f"      {c['note']}")
                continue
            L.append(f"  [{c['statut']}] {c['racine']} → {c['cible']}")
            for ch in c["chemins"]:
                L.append(f"      chemin : {' → '.join(ch['chemin'])}{texte_levee(ch)}")
            if "levee_complete" in c:
                L.append(f"      levée complète : {c['levee_complete']}")
            if c.get("reexamen"):
                L.append(f"      réexamen (pas une levée) : {c['reexamen']}")
            if c.get("sortie_du_perimetre"):
                s = c["sortie_du_perimetre"]
                L.append(f"      sortie du périmètre prévue : {s['etape']} : {s['note']}")
            if c.get("note"):
                L.append(f"      note : {c['note']}")
            if c.get("imports"):
                L.append("      imports directs hors test (fichier:première ligne, lignes) :")
                for i in c["imports"]:
                    cl = f" [{i['classe']}]" if "classe" in i else ""
                    L.append(f"        {i['fichier']}:{i['premiere_ligne']} "
                             f"({i['lignes']}){cl}")
    L.append("")
    L.append("DEP-5 : arêtes internes non normales, ignorées par les règles :")
    for a in doc["dep5_aretes_non_normales"]:
        L.append(f"  [{a['genre']}] {a['de']} → {a['vers']}")
    if not doc["dep5_aretes_non_normales"]:
        L.append("  aucune")
    if doc["dependances_hors_workspace"]:
        L.append("Dépendances par chemin hors workspace :")
        for a in doc["dependances_hors_workspace"]:
            L.append(f"  {a['de']} → {a['chemin']} ({a['genre']})")
    lock = doc["cargo_lock"]
    L.append("")
    if lock.get("present"):
        etat = "cohérent avec les Cargo.toml" if not lock["ecarts"] else \
            f"{len(lock['ecarts'])} écart(s) : " + json.dumps(lock["ecarts"], ensure_ascii=False)
        L.append(f"Cargo.lock (version {lock['version']}) : {etat}")
    else:
        L.append("Cargo.lock : absent")
    ct = doc["cargo_tree"]
    if ct is None:
        L.append("Confrontation à cargo tree : non demandée (NOT RUN)")
    else:
        src = ct.get("commande") or "commande non enregistrée"
        if ct["source"] == "fichier":
            src = f"relecture de {ct['fichier']} ; {src}"
        L.append(f"Confrontation à cargo tree ({src}) : "
                 + ("arêtes internes identiques" if ct["identiques"] else "ÉCARTS")
                 + f" ({ct['aretes_internes_cargo_tree']} arêtes cargo tree, "
                   f"{ct['aretes_internes_cargo_toml']} arêtes Cargo.toml)")
        if ct.get("version_cargo"):
            L.append(f"  {ct['version_cargo']}")
        for x in ct["seulement_cargo_tree"]:
            L.append(f"  seulement dans cargo tree : {x}")
        for x in ct["seulement_cargo_toml"]:
            L.append(f"  seulement dans les Cargo.toml : {x}")
    b = doc["bilan"]
    L.append("")
    L.append(f"Bilan : {b['violation']} violation(s), {b['dérogation']} dérogation(s), "
             f"{b['admis']} lien(s) admis, {b['remarque']} remarque(s)")
    return "\n".join(L) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description="Contrôle des règles DEP-1 à DEP-5 (mode rapport).")
    ap.add_argument("--racine", default=str(Path(__file__).resolve().parent.parent),
                    help="racine du dépôt (défaut : parent de tools/)")
    ap.add_argument("--format", choices=("texte", "json"), default="texte")
    ap.add_argument("--sortie", help="fichier de sortie (UTF-8, fins de ligne LF)")
    ap.add_argument("--regles", default=",".join(REGLES),
                    help="règles évaluées parmi DEP-1 à DEP-4, séparées par des virgules "
                         "(défaut : toutes) ; DEP-5 s'applique toujours, elle est acceptée sans "
                         "effet ; liste vide refusée (code 2)")
    ap.add_argument("--strict", action="store_true",
                    help="code 1 s'il reste une violation non couverte par une dérogation")
    ap.add_argument("--cargo-tree", action="store_true",
                    help="confronter le graphe à cargo tree (racine du dépôt seulement)")
    ap.add_argument("--cargo-tree-depuis", help="relire une sortie de cargo tree archivée")
    ap.add_argument("--cargo-tree-brut", help="archiver la sortie brute de cargo tree")
    ap.add_argument("--cargo-tree-cible", default="all", help="valeur de --target (défaut all)")
    ap.add_argument("--cargo", default="cargo", help="exécutable cargo")
    args = ap.parse_args(argv)
    racine = Path(args.racine).resolve()
    try:
        doc = construire(args, racine)
    except ErreurEntree as e:
        print(f"check_deps : {e}", file=sys.stderr)
        return 2
    if args.format == "json":
        sortie = json.dumps(doc, ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    else:
        sortie = rendre_texte(doc)
    if args.sortie:
        with open(args.sortie, "w", encoding="utf-8", newline="\n") as f:
            f.write(sortie)
    else:
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
        sys.stdout.write(sortie)
    if args.strict and doc["bilan"]["violation"] > 0:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
