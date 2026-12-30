#!/usr/bin/env python3
"""Notices tierces (THIRD_PARTY_NOTICES) par produit livré.

Ligne IND-I5-12 de docs/backlog.csv, point L18 et § 6 (tableau des fichiers) de
docs/product/OPEN_SOURCE_STRATEGY.md. Pour chaque produit livré (table PRODUITS), l'outil :

* lance `cargo tree -e normal --offline --locked -p <paquet> --target <cible> --prefix depth
  --no-dedupe` depuis la racine du dépôt (charger l'environnement par `source tools/env.sh`) ;
  `cargo tree` ne compile rien, `--locked` interdit toute réécriture du Cargo.lock, dont
  l'empreinte est vérifiée avant et après ;
* sépare les composants **liés** au binaire (atteints depuis la racine sans traverser de macro
  procédurale) des composants **utilisés à la compilation seulement** (macros procédurales et ce
  qu'elles seules atteignent), ces derniers étant cités à part par prudence ;
* lit, pour chaque composant du registre, le champ `license` ou `license-file` de son Cargo.toml
  dans l'archive `.crate` du cache cargo local (`$CARGO_HOME/registry/cache/*/`), après avoir
  vérifié que son SHA-256 est celui du Cargo.lock, et copie les fichiers LICENSE*, LICENCE*,
  COPYING*, NOTICE*, COPYRIGHT*, UNLICENSE* de sa racine (et du dossier LICENSES/ s'il existe),
  plus les fichiers complémentaires connus (table COMPLEMENTS) et les textes repris au dépôt
  d'origine quand l'archive n'en a pas (table TEXTES_AU_COMMIT) ; à défaut d'archive, le dossier
  extrait (`registry/src`) est lu et la fiche le signale ;
* joint, pour les composants de la table TEXTES_AMONT, dont l'archive n'a aucun fichier de
  licence, le texte repris une fois pour toutes chez l'auteur (`tools/licences_amont/`, empreinte
  contrôlée), et dit d'où il vient ;
* lance `cargo tree -e normal,features ... -i <nom>@<version>` pour les composants dont le
  contenu compilé dépend d'une fonctionnalité (table CONDITIONNELS) et consigne l'effet ;
* relève, dans les sources de chaque composant, les fichiers qui portent une mention de droits
  d'auteur ou un identifiant SPDX (inventaire seulement, à relire : non examinés un à un) ;
* consigne, pour chaque expression à alternative (OR), la branche retenue et son motif (règle
  CHOIX ci-dessous), et signale ce qui demande une attention : copyleft (retenu ou écarté),
  licence absente, licence non reconnue, licence de police, texte manquant ;
* relève ce que le dépôt déclare pour l'application Android (catalogue de versions, fichiers
  Gradle, wrapper) sans lancer Gradle : la résolution des artefacts est NOT RUN ;
* confronte le résultat à l'annexe A de docs/SBOM.md et liste les écarts.

Sorties, toutes dans le dossier `--sortie` (par défaut research/reports/data/notices_tierces) :
un fichier THIRD_PARTY_NOTICES_<produit>.txt par produit, THIRD_PARTY_NOTICES_global.txt et
inventaire.json ; exception : les deux avis joints à l'AAR vont dans apps/android/sdk/licenses. Textes UTF-8, fins de ligne LF, ni date, ni chemin absolu, ni révision git :
deux exécutions sur les mêmes entrées (Cargo.lock, registre, chaîne Rust, fichiers Gradle,
docs/SBOM.md) donnent des fichiers identiques octet pour octet.

`--verifier` n'écrit rien : il rend 1 si l'empreinte du Cargo.lock enregistrée dans
l'inventaire archivé diffère de celle du Cargo.lock courant, ou si une sortie régénérée en
mémoire diffère d'un fichier archivé (ou s'il en manque un) ; 0 si tout correspond. Les
entrées propres à la machine (version de rustc, fichier de notices de la bibliothèque standard,
cibles installées) ne font qu'un AVERTISSEMENT : la régénération reprend celles de l'inventaire
archivé ; `--strict` en fait aussi un écart (code 1). Code 2 : racine refusée, cargo en échec,
composant absent du registre, archive d'empreinte différente, entrée illisible.

Usage :
    python -I -X utf8 tools/third_party_notices.py [--racine DOSSIER] [--sortie DOSSIER]
        [--cargo CHEMIN] [--rustc CHEMIN] [--verifier [--strict]]

Bibliothèque standard seule (Python 3.11, tomllib). Aucun accès réseau, aucune écriture hors
du dossier de sortie, aucun Cargo.lock créé ni modifié.
"""

import argparse
import gzip
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tomllib
from pathlib import Path, PurePosixPath

FORMAT = "vorqalux-third-party-notices-1"
SORTIE_DEFAUT = "research/reports/data/notices_tierces"
INVENTAIRE = "inventaire.json"
GLOBAL = "THIRD_PARTY_NOTICES_global.txt"

# Produits livrés. `cibles` : triplets pour lesquels le produit est construit et distribué.
# `construction` : commande de construction supposée, le paquet construit SEUL (une construction
# groupée de plusieurs paquets unifie les fonctionnalités et peut changer l'arbre).
CIBLES_CAPI = ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "x86_64-apple-darwin",
               "aarch64-apple-darwin")
CIBLES_ANDROID = ("aarch64-linux-android", "x86_64-linux-android")
PRODUITS = (
    # Outil de recherche : paquet et binaire nommés vorqalux jusqu'à IND-I2-13 (vorqalux-lab
    # depuis) ; le produit garde son identifiant et ses fichiers de notices.
    {"id": "vorqalux", "paquet": "vorqalux-lab", "dossier": "apps/cli",
     "cibles": ("x86_64-pc-windows-msvc",),
     "construction": "cargo build --release --offline -p vorqalux-lab (paquet seul, cible "
                     "x86_64-pc-windows-msvc)",
     "fichier": "THIRD_PARTY_NOTICES_vorqalux.txt",
     "titre": "outil de recherche en ligne de commande vorqalux-lab (apps/cli), binaire "
              "vorqalux-lab.exe"},
    # Paquet renommé vorqalux-desktop à l'étape MIG-1b, binaire vorqalux-tx.exe renommé
    # vorqalux.exe à IND-I2-13 ; le produit garde son identifiant et ses fichiers de notices.
    {"id": "vorqalux-tx", "paquet": "vorqalux-desktop", "dossier": "apps/desktop",
     "cibles": ("x86_64-pc-windows-msvc",),
     "construction": "cargo build --release --offline -p vorqalux-desktop (paquet seul, cible "
                     "x86_64-pc-windows-msvc)",
     "fichier": "THIRD_PARTY_NOTICES_vorqalux-tx.txt",
     "titre": "application Windows vorqalux (apps/desktop), binaire vorqalux.exe"},
    # Même application sous Linux (IND-I2-41) : arbre différent, donc notices à part, pour que
    # celles de Windows ne citent rien qui n'y soit pas lié. Régénérées sur la machine qui construit les
    # paquets (tools/build-linux-packages.sh, IND-I2-45).
    {"id": "vorqalux-linux", "paquet": "vorqalux-desktop", "dossier": "apps/desktop",
     "cibles": ("x86_64-unknown-linux-gnu",),
     "construction": "cargo build --release --offline -p vorqalux-desktop (paquet seul, cible "
                     "x86_64-unknown-linux-gnu)",
     "fichier": "THIRD_PARTY_NOTICES_vorqalux-linux.txt",
     "titre": "application vorqalux pour Linux (apps/desktop), binaire vorqalux"},
    # Même application sous macOS (IND-I2-46, IND-I2-48), pour la même raison. Ce fichier est celui
    # que tools/build-macos-app.sh met dans VORQALUX.app.
    {"id": "vorqalux-macos", "paquet": "vorqalux-desktop", "dossier": "apps/desktop",
     "cibles": ("x86_64-apple-darwin", "aarch64-apple-darwin"),
     "construction": "tools/build-macos-app.sh app (cargo build --release --offline -p "
                     "vorqalux-desktop, une fois par cible, puis lipo)",
     "fichier": "THIRD_PARTY_NOTICES_vorqalux-macos.txt",
     "titre": "application vorqalux pour macOS (apps/desktop), binaire universel vorqalux"},
    {"id": "libvq_ffi-android", "paquet": "vq-ffi", "dossier": "crates/ffi",
     "cibles": ("aarch64-linux-android", "x86_64-linux-android"),
     "construction": "cargo ndk -t arm64-v8a -t x86_64 --platform <API> -o <sortie> build "
                     "--release -p vq-ffi (paquet seul, tools/build-android-libs.sh)",
     "fichier": "THIRD_PARTY_NOTICES_libvq_ffi-android.txt",
     "titre": "bibliothèque native du récepteur Android (crates/ffi), libvq_ffi.so des ABI "
              "arm64-v8a et x86_64 de l'APK"},
    # Interface C (tools/build-capi-archive.sh) : un fichier par bibliothèque, pour les quatre cibles
    # de l'archive. Les arbres n'y diffèrent que par windows-link et libc : la ligne « Cibles » de
    # chaque fiche dit où le composant est lié. `fenetre` : voir non_couverts.
    {"id": "vorqalux-capi-rx", "paquet": "vorqalux-capi-rx", "dossier": "crates/capi/rx",
     "cibles": CIBLES_CAPI, "fenetre": False,
     "construction": "cargo rustc --release --offline --locked -p vorqalux-capi-rx --lib (paquet "
                     "seul, sur la machine de la cible, tools/build-capi-archive.sh)",
     "fichier": "THIRD_PARTY_NOTICES_vorqalux-capi-rx.txt",
     "titre": "bibliothèque C de réception vorqalux_rx (crates/capi/rx)"},
    {"id": "vorqalux-capi-tx", "paquet": "vorqalux-capi-tx", "dossier": "crates/capi/tx",
     "cibles": CIBLES_CAPI, "fenetre": False,
     "construction": "cargo rustc --release --offline --locked -p vorqalux-capi-tx --lib (paquet "
                     "seul, sur la machine de la cible, tools/build-capi-archive.sh)",
     "fichier": "THIRD_PARTY_NOTICES_vorqalux-capi-tx.txt",
     "titre": "bibliothèque C d'émission vorqalux_tx (crates/capi/tx)"},
    # Les deux mêmes pour Android, dans l'AAR du SDK Kotlin (apps/android/sdk, dossier licenses/) : à
    # part, pour que les avis des archives C ne citent pas le NDK et ceux de l'AAR rien d'autre. Écrits dans
    # le module, où la fabrication de l'AAR les lit : research/reports/data n'est pas dans le dépôt public.
    # `publie` : avis joint tel quel, sans rien qui reste à faire (INACHEVE).
    # tools/build-android-sdk-libs.sh les construit dans une même commande : mêmes composants que chaque
    # paquet seul (vu par cargo tree le 2026-12-30 pour les deux cibles).
    {"id": "vorqalux-sdk-android-rx", "paquet": "vorqalux-capi-rx", "dossier": "crates/capi/rx",
     "cibles": CIBLES_ANDROID, "fenetre": False, "publie": True,
     "construction": "tools/build-android-sdk-libs.sh (cargo ndk, release)",
     "fichier": "apps/android/sdk/licenses/THIRD_PARTY_NOTICES_vorqalux_rx.txt",
     "titre": "bibliothèque de réception du SDK Kotlin (crates/capi/rx), libvorqalux_rx.so des ABI "
              "arm64-v8a et x86_64 de l'AAR"},
    {"id": "vorqalux-sdk-android-tx", "paquet": "vorqalux-capi-tx", "dossier": "crates/capi/tx",
     "cibles": CIBLES_ANDROID, "fenetre": False, "publie": True,
     "construction": "tools/build-android-sdk-libs.sh (cargo ndk, release)",
     "fichier": "apps/android/sdk/licenses/THIRD_PARTY_NOTICES_vorqalux_tx.txt",
     "titre": "bibliothèque d'émission du SDK Kotlin (crates/capi/tx), libvorqalux_tx.so des ABI "
              "arm64-v8a et x86_64 de l'AAR"},
)
NOTE_CONSTRUCTION = (
    "Périmètre : composants de l'arbre des dépendances normales (cargo tree -e normal) du paquet "
    "construit seul. Les dépendances des scripts de construction (build-dependencies) ne sont "
    "pas citées : elles s'exécutent sur la machine de construction, leur code n'est pas lié au "
    "binaire, et leur liste dépend du système de cette machine (choix décidé le 2026-12-06 par "
    "délégation du propriétaire, révisable par lui). Un binaire construit avec d'autres paquets "
    "dans la même commande (plusieurs -p) peut avoir un arbre différent : régénérer dans ce cas.")
# Produits confrontés à docs/SBOM.md, dont l'annexe A date du 2026-12-02 : l'application pour Linux et
# celle pour macOS n'y ont pas de colonne (leurs crates sont au § 3 du même document) et ne sont donc
# pas confrontées ; les bibliothèques de l'interface C non plus.
SBOM_ETIQUETTES = {"vorqalux": "CLI", "vorqalux-tx": "TX", "libvq_ffi-android": "FFI"}
# docs/SBOM.md a établi la colonne FFI pour aarch64-linux-android seulement.
SBOM_CIBLE = {"vorqalux": "x86_64-pc-windows-msvc", "vorqalux-tx": "x86_64-pc-windows-msvc",
              "libvq_ffi-android": "aarch64-linux-android"}

# Fichiers de licence hors de la racine du composant, connus et à reproduire.
# epaint_default_fonts : licences des polices du dossier fonts/ (toutes reproduites, même celles
# des polices non compilées : voir CONDITIONNELS).
# tracing-core : module `spin` vendu (spin 0.5.2), compilé sans la fonctionnalité `std`
# (src/lib.rs, `#[cfg(not(feature = "std"))] pub(crate) mod spin;`).
COMPLEMENTS = {
    "epaint_default_fonts": (
        "fonts/Hack-Regular.txt", "fonts/OFL.txt", "fonts/UFL.txt", "fonts/egui-icons.txt",
        "fonts/emoji-icon-font-mit-license.txt"),
    "tracing-core": ("src/spin/LICENSE",),
}

# Fichiers de licence d'un module compilé pour certaines cibles seulement : reproduits dans les
# notices des produits de ces cibles, signalés comme non reproduits dans les autres.
# rfd : module `window_identifier` (tiré d'ashpd), compilé avec le portail du bureau
# (src/backend.rs), donc sous Linux seulement.
COMPLEMENTS_PAR_CIBLE = {
    "rfd": {"src/backend/xdg_desktop_portal/window_identifier/LICENSE":
            ("x86_64-unknown-linux-gnu",)},
}

# Textes de licence absents de l'archive d'un composant, repris à son dépôt d'origine pour une version
# précise et rangés dans tools/licences_amont/ : (chemin au dépôt, fichier, SHA-256). L'outil contrôle
# l'empreinte de chaque fichier, et que l'archive du registre dit bien venir du même commit
# (.cargo_vcs_info.json) ; une autre version du composant n'en reçoit rien et garde ses points
# « TEXTE MANQUANT ».
TEXTES_AU_COMMIT = {
    ("accesskit", "0.25.2"): {
        "depot": "github.com/AccessKit/accesskit",
        "commit": "f3026222559c7f5f46d8f25cb7404de68eb149f0",
        "textes": (
            ("LICENSE-APACHE", "accesskit-0.25.2-LICENSE-APACHE.txt",
             "62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a"),
            ("LICENSE-MIT", "accesskit-0.25.2-LICENSE-MIT.txt",
             "23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3"),
            ("LICENSE.chromium", "accesskit-0.25.2-LICENSE.chromium.txt",
             "845022e0c1db1abb41a6ba4cd3c4b674ec290f3359d9d3c78ae558d4c0ed9308"))},
    ("spirv", "0.4.0+sdk-1.4.341.0"): {
        "depot": "github.com/gfx-rs/rspirv",
        "commit": "8afc3d0ac8e158128cd1410bb2e4b4c26ab11bb4",
        "textes": (
            ("LICENSE", "spirv-0.4.0+sdk-1.4.341.0-LICENSE.txt",
             "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"),)},
}

# Textes repris chez l'auteur pour les composants MIT dont l'archive n'a aucun fichier de licence
# (IND-I2-48, docs/SBOM.md § 3), le 2026-12-26, au commit que chaque archive déclare
# (.cargo_vcs_info.json). Par composant et version exacte : (fichier de tools/licences_amont, nom
# donné sur la fiche), puis la provenance. Une autre version n'a pas d'entrée : son texte manque
# de nouveau, et l'outil le dit.
LICENCES_AMONT = {
    "ndk-29.0.14033849-bionic-NOTICE.txt":
        "4aeb8d05880d7382621b1d76621099c511e57c12dcb1e17b9667a42c4d13f5fd",
    "ndk-29.0.14033849-llvm-NOTICE.txt":
        "f96f763beb66a7ba7a667647fc64c0226ace875e590c831fdd9579ec1c1d91e1",
    "MIT-Steven-Sheldon.txt": "e353f37b12aefbb9f9b29490e837cfee05d9bda70804b3562839a3285c1df1e5",
    "objc2-LICENSE.md.txt": "7f976f7e9cb2d87df7230606feb932c3f21ac0e664045a775b600046ff850c54",
}


def _objc2_ancien(commit):
    return ((("MIT-Steven-Sheldon.txt", "LICENSE.txt du dépôt d'origine"),),
            f"texte repris au dépôt d'origine (github.com/madsmtm/objc2, commit {commit}, "
            "LICENSE.txt)")


def _objc2_recent(commit):
    return ((("objc2-LICENSE.md.txt", "LICENSE.md du dépôt d'origine"),
             ("MIT-Steven-Sheldon.txt", "LICENSE.txt antérieur du dépôt d'origine")),
            f"au dépôt d'origine (github.com/madsmtm/objc2, commit {commit}), LICENSE.md déclare la "
            "licence MIT sans en donner le texte ; texte MIT joint : celui du LICENSE.txt que ce "
            "dépôt portait jusqu'au commit cfb199226661 (2025-01-22)")


TEXTES_AMONT = {
    ("block2", "0.5.1"): _objc2_ancien("4fc083f1c6d6"),
    ("block2", "0.6.2"): _objc2_recent("b4167b582b2f"),
    ("dispatch", "0.2.0"): (
        (("MIT-Steven-Sheldon.txt", "LICENSE.txt de rust-objc, même auteur"),),
        "aucun fichier de licence non plus au dépôt d'origine (github.com/SSheldon/rust-dispatch, "
        "commit 82d6c7a5b75d ; ticket 18 du dépôt) ; licence MIT déclarée par le Cargo.toml, auteur "
        "Steven Sheldon ; texte MIT joint : celui du même auteur pour github.com/SSheldon/rust-objc"),
    ("objc-sys", "0.3.5"): _objc2_ancien("4fc083f1c6d6"),
    ("objc2", "0.5.3"): _objc2_ancien("5237cbf081d0"),
    ("objc2", "0.6.5"): _objc2_recent("d7d2fa23ceaa"),
    ("objc2-app-kit", "0.2.2"): _objc2_ancien("e282618be4c3"),
    ("objc2-encode", "4.1.0"): _objc2_recent("8d214f547736"),
    ("objc2-foundation", "0.2.2"): _objc2_ancien("e282618be4c3"),
    ("objc2-foundation", "0.3.2"): _objc2_recent("7b1abfd750a2"),
}

# libunwind, liée statiquement par le NDK aux bibliothèques Android du SDK Kotlin (hors cargo tree) :
# avis de la chaîne LLVM du NDK, copié à l'octet. tools/build-android-sdk-libs.sh refuse un NDK dont
# l'avis n'est pas celui-ci.
NDK_LLVM = {
    "nom": "libunwind (LLVM 21.0.0)", "ndk": "29.0.14033849 (r29-beta4)",
    "source": "toolchains/llvm/prebuilt/windows-x86_64/NOTICE",
    "bibliotheque": "toolchains/llvm/prebuilt/windows-x86_64/lib/clang/21/lib/linux/<architecture>/"
                    "libunwind.a",
    "fichier": "ndk-29.0.14033849-llvm-NOTICE.txt",
}
# Objets de démarrage crtbegin_so.o et crtend_so.o, liés de même. L'avis du sysroot du NDK n'est pas rangé par
# objet : tous ses blocs BSD dont « The Android Open Source Project », le détenteur de bionic, est le seul titulaire
# sont repris à la lettre, dans l'ordre. tools/build-android-sdk-libs.sh refuse un NDK dont l'avis n'a pas l'empreinte `sha256`.
NDK_BIONIC = {
    "source": "toolchains/llvm/prebuilt/windows-x86_64/sysroot/NOTICE",
    "sha256": "2905ac5c59628352af990c748a8f4c3675a04f36eca7914612e3068661d2c6a6",
    "blocs": 18, "fichier": "ndk-29.0.14033849-bionic-NOTICE.txt",
}
# Composants sans fichier de licence dans leur archive : texte du composant voisin, de la même organisation et sous la
# même licence. Employé pour les avis joints à l'AAR (`publie`) ; ailleurs, le manque reste signalé.
TEXTES_VOISINS = {(n, v): (("jni-sys", "0.4.1"), "LICENSE-APACHE", "github.com/jni-rs")
                  for n, v in (("jni", "0.22.4"), ("jni-macros", "0.22.4"), ("jni-sys-macros", "0.4.1"))}
# Ce qu'un avis joint à un paquet publié ne doit pas dire : un travail qui reste à faire.
INACHEVE = re.compile(r"MANQUANT|NOT RUN|NON VÉRIFI|à vérifier|à joindre|à reprendre|à examiner")

# Composants dont le contenu compilé dépend d'une fonctionnalité cargo. L'outil lit les
# fonctionnalités activées par `cargo tree -e normal,features -i <nom>@<version>` pour chaque
# produit et cible, et consigne l'effet sur la fiche. Lignes citées : sources de la version
# 0.38.0 d'epaint_default_fonts et 0.36 de tracing-core (à revoir à chaque changement de version).
CONDITIONNELS = {
    "epaint_default_fonts": {
        "fonctionnalite": "monochrome_emoji_fonts",
        "si_active": (
            "fonctionnalité monochrome_emoji_fonts ACTIVÉE : polices compilées Hack-Regular.ttf, "
            "Ubuntu-Light.ttf, egui-icons.ttf, NotoEmoji-Regular.ttf (OFL-1.1, fonts/OFL.txt) et "
            "emoji-icon-font.ttf (MIT, fonts/emoji-icon-font-mit-license.txt)"),
        "si_inactive": (
            "fonctionnalité monochrome_emoji_fonts non activée : polices compilées "
            "Hack-Regular.ttf (MIT et Bitstream Vera License, fonts/Hack-Regular.txt), "
            "Ubuntu-Light.ttf (Ubuntu Font Licence 1.0, fonts/UFL.txt) et egui-icons.ttf "
            "(sous-ensemble de cinq glyphes d'emoji-icon-font, MIT, fonts/egui-icons.txt et "
            "fonts/emoji-icon-font-mit-license.txt) ; NON compilées : NotoEmoji-Regular.ttf "
            "(OFL-1.1) et emoji-icon-font.ttf complète (src/lib.rs l. 33-34 et 56-57) ; "
            "fonts/OFL.txt reproduit par prudence, OFL-1.1 figurant dans la licence déclarée"),
    },
    "tracing-core": {
        "fonctionnalite": "std",
        "si_active": (
            "fonctionnalité std activée : module spin vendu non compilé (src/lib.rs l. 271 à "
            "274) ; src/spin/LICENSE reproduit par prudence"),
        "si_inactive": (
            "fonctionnalité std non activée : module spin vendu compilé (src/lib.rs l. 271 à "
            "274) ; src/spin/LICENSE (spin 0.5.2, MIT, autre titulaire) à joindre"),
    },
}

# Remarques relevées à la main dans les en-têtes de sources d'une version précise d'un
# composant ; reportées en point d'attention. Pour une autre version, l'outil demande de les
# revoir au lieu de les appliquer.
REMARQUES = {
    "accesskit": ("0.25.2", (
        "src/lib.rs l. 6 à 9 : code dérivé de l'abstraction d'accessibilité de Chromium (« The "
        "Chromium Authors »), sous une licence « BSD-style » renvoyant à un fichier "
        "LICENSE.chromium absent de l'archive : texte BSD-3-Clause reproduit, repris au dépôt "
        "d'origine (table TEXTES_AU_COMMIT)",
        "src/geometry.rs l. 6 à 10 : code dérivé de kurbo (« Copyright 2018 The kurbo Authors », "
        "Apache-2.0 ou MIT) : mention reprise ici")),
}

# Éléments tiers incorporés au code du projet lui-même (hors cargo tree), par crate du projet.
# Les motifs ArUco sont dans vq-p0 depuis MIG-5 (crates/phy/src/aruco.rs avant) : tout produit
# qui lie vq-phy lie aussi vq-p0.
INCORPORES = {
    "vq-p0": ("Motifs des marqueurs ArUco DICT_4X4_50 (identifiants 0 à 3) produits avec "
              "OpenCV 5.0.0 (cv2.aruco.generateImageMarker) et figés dans "
              "crates/vq-p0/src/aruco.rs (l. 1 à 5) ; licence d'OpenCV déclarée Apache-2.0 par "
              "son éditeur pour les versions 4.5 et suivantes, NON VÉRIFIÉE "
              "(docs/product/OPEN_SOURCE_STRATEGY.md § 5.2) ; citée par prudence."),
}

# Règle de choix des expressions à alternative (décidée le 2026-12-06 par délégation du
# propriétaire, révisable par lui). Rang croissant = préférence décroissante.
PREFERENCE = (
    "Apache-2.0", "MIT", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Zlib", "0BSD", "Unicode-3.0",
    "Unicode-DFS-2016", "BSL-1.0", "Unlicense", "CC0-1.0", "OFL-1.1", "Ubuntu-font-1.0",
)
PERMISSIVES = set(PREFERENCE) - {"OFL-1.1", "Ubuntu-font-1.0"}
POLICES = {"OFL-1.1", "Ubuntu-font-1.0"}
EXCEPTIONS = {"LLVM-exception"}
COPYLEFT_PREFIXES = ("GPL-", "LGPL-", "AGPL-", "MPL-", "EPL-", "CDDL-", "EUPL-", "OSL-",
                     "CC-BY-SA-")
REGLE_CHOIX = (
    "Règle de choix des licences à alternative (OR), décidée le 2026-12-06 par délégation du "
    "propriétaire, révisable par lui : (1) écarter toute branche contenant une licence à "
    "copyleft ; (2) préférer la branche dont le texte figure dans les fichiers du composant, "
    "pour que la notice soit complète ; (3) puis l'ordre " + ", ".join(PREFERENCE) +
    " (Apache-2.0 d'abord : licence du projet, DEC-06, et licence de brevet explicite). Tous "
    "les textes permissifs fournis par le composant sont reproduits, y compris ceux des "
    "branches non retenues, parce qu'ils portent souvent seuls les mentions de droits "
    "d'auteur ; seuls les textes reconnus comme appartenant uniquement à une branche "
    "à copyleft écartée ne sont pas reproduits.")

# Reconnaissance des textes (heuristique : expressions caractéristiques, casse et espaces
# ignorés). Clé : famille de licence. Les licences à copyleft se reconnaissent à leur titre,
# cherché dans les TETE premiers caractères seulement : le texte de la GPL-2.0 cite la « GNU
# Library General Public License » dans son corps.
TETE = 400
SIGNATURES_TITRE = (
    ("AGPL", ("gnu affero general public license",)),
    ("LGPL", ("gnu lesser general public license",)),
    ("LGPL", ("gnu library general public license",)),
    ("GPL", ("gnu general public license",)),
    ("MPL", ("mozilla public license",)),
)
# MIT : deux expressions, parce que la première (« permission is hereby granted, free of
# charge ») ouvre aussi les textes Unicode, OFL, Ubuntu Font et Bitstream Vera ; la seconde est
# propre au texte MIT (« to deal in the Software without restriction »).
SIGNATURES = (
    ("Apache-2.0", ("apache license", "version 2.0")),
    ("LLVM-exception", ("llvm exceptions",)),
    ("MIT", ("permission is hereby granted, free of charge",
             "to deal in the software without restriction")),
    ("BSD-3-Clause", ("redistribution and use in source and binary forms", "endorse or promote")),
    ("BSD-2-Clause", ("redistribution and use in source and binary forms",)),
    ("ISC", ("permission to use, copy, modify, and/or distribute this software",
             "provided that the above copyright notice")),
    ("0BSD", ("permission to use, copy, modify, and/or distribute this software",)),
    ("Zlib", ("altered source versions must be plainly marked",)),
    ("Unicode-3.0", ("unicode", "data files")),
    ("Unlicense", ("free and unencumbered software released into the public domain",)),
    ("OFL-1.1", ("sil open font license",)),
    ("Ubuntu-font-1.0", ("ubuntu font licence",)),
    ("Bitstream-Vera", ("bitstream vera license",)),
    ("BSL-1.0", ("boost software license",)),
)
# Licences de polices reconnues dans un texte, avec leur condition propre (signalée sur la fiche).
CONDITIONS_POLICE = {
    "Bitstream-Vera": ("Bitstream Vera License : une version modifiée de la police doit être "
                       "renommée sans « Bitstream » ni « Vera » ; la police ne peut être vendue "
                       "seule ; mentions à joindre"),
    "OFL-1.1": ("SIL Open Font License 1.1 : noms de police réservés éventuels, renommage d'une "
                "version modifiée ; la police ne peut être vendue seule ; texte à joindre"),
    "Ubuntu-font-1.0": ("Ubuntu Font Licence 1.0 : règles de nommage d'une version modifiée "
                        "(renommage, ou nom d'origine suivi de « derivative ») ; texte à "
                        "joindre"),
}
# Mentions de droits dans les sources (relevé pour l'inventaire, non examinées une à une).
EXT_SOURCES = {".rs", ".c", ".h", ".cc", ".cpp", ".hpp", ".s", ".wgsl", ".glsl"}
MENTION_DROITS = re.compile(rb"copyright\s*(\(c\)|\xc2\xa9|[12][0-9]{3})|spdx-license-identifier",
                            re.I)

FICHIER_LICENCE = re.compile(r"^(licen[cs]e|copying|notice|copyright|unlicense)", re.I)
AUTRE_LICENCE = re.compile(r"(licen[cs]e|copying|notice|copyright|\bofl\b|\bufl\b)", re.I)
EXT_CODE = {".rs", ".toml", ".lock", ".json", ".yml", ".yaml", ".sh", ".py", ".c", ".h",
            ".ttf", ".otf", ".png", ".svg", ".html", ".js", ".css", ".wgsl"}
LIGNE_ARBRE = re.compile(r"^(\d+)(\S+) v(\S+)(.*)$")


class Erreur(Exception):
    """Erreur d'entrée ou d'exécution : code de retour 2."""


# ----------------------------------------------------------------------------------------------
# Utilitaires
# ----------------------------------------------------------------------------------------------

def sha256_octets(donnees):
    return hashlib.sha256(donnees).hexdigest()


def executer(commande, racine):
    env = dict(os.environ)
    env["CARGO_TERM_COLOR"] = "never"
    try:
        res = subprocess.run(commande, cwd=racine, capture_output=True, env=env)
    except OSError as exc:
        raise Erreur(f"commande introuvable : {commande[0]} ({exc.strerror})") from None
    sortie = res.stdout.decode("utf-8", errors="replace")
    erreur = res.stderr.decode("utf-8", errors="replace")
    return res.returncode, sortie, erreur


def masquer(texte, remplacements):
    """Remplace les chemins de la machine (racine, CARGO_HOME, dossier personnel) par des noms
    symboliques, quels que soient le séparateur et la casse ; le plus long d'abord."""
    for chemin, nom in sorted(remplacements, key=lambda r: -len(str(r[0]))):
        if not chemin:
            continue
        morceaux = [re.escape(m) for m in re.split(r"[\\/]+", str(chemin)) if m]
        if not morceaux:
            continue
        motif = r"[\\/]+".join(morceaux)
        if str(chemin).startswith(("/", "\\")):
            motif = r"[\\/]+" + motif
        texte = re.sub(motif, lambda _m: nom, texte, flags=re.I)
    return texte


def verifier_racine(racine):
    code, sortie, _ = executer(["git", "rev-parse", "--show-toplevel"], racine)
    if code != 0:
        raise Erreur("la racine indiquée n'est pas dans un dépôt git")
    if Path(sortie.strip()).resolve() != racine.resolve():
        raise Erreur("la racine indiquée n'est pas la racine du dépôt git : cargo refusé")
    code, _, _ = executer(["git", "ls-files", "--error-unmatch", "Cargo.lock"], racine)
    if code != 0:
        raise Erreur("Cargo.lock absent ou non suivi par git à la racine : cargo refusé")


def normaliser_texte(octets):
    """Texte de licence : BOM retiré, fins de ligne LF, fin de fichier unique. Signale un
    décodage de repli."""
    repli = False
    if octets.startswith(b"\xef\xbb\xbf"):
        octets = octets[3:]
    try:
        texte = octets.decode("utf-8")
    except UnicodeDecodeError:
        texte = octets.decode("latin-1")
        repli = True
    texte = texte.replace("\r\n", "\n").replace("\r", "\n")
    lignes = [ligne.rstrip() for ligne in texte.split("\n")]
    while lignes and not lignes[-1]:
        lignes.pop()
    while lignes and not lignes[0]:
        lignes.pop(0)
    return "\n".join(lignes) + "\n", repli


def familles_detectees(texte):
    plat = " ".join(texte.lower().replace("’", "'").split())
    trouve = set()
    for famille, motifs in SIGNATURES_TITRE:
        if not (trouve & {"AGPL", "LGPL", "GPL"}) and all(m in plat[:TETE] for m in motifs):
            trouve.add(famille)
    for famille, motifs in SIGNATURES:
        if famille in trouve:
            continue
        if all(m in plat for m in motifs):
            if famille == "BSD-2-Clause" and "BSD-3-Clause" in trouve:
                continue
            if famille == "0BSD" and "ISC" in trouve:
                continue
            trouve.add(famille)
    return trouve


def famille(identifiant):
    for prefixe, nom in (("LGPL-", "LGPL"), ("AGPL-", "AGPL"), ("GPL-", "GPL"),
                         ("MPL-", "MPL")):
        if identifiant.startswith(prefixe):
            return nom
    return identifiant


def est_copyleft(identifiant):
    return identifiant.startswith(COPYLEFT_PREFIXES)


# ----------------------------------------------------------------------------------------------
# Expressions SPDX
# ----------------------------------------------------------------------------------------------

def lexer_spdx(expression):
    texte = expression.replace("/", " OR ").replace("(", " ( ").replace(")", " ) ")
    return texte.split()


def analyser_spdx(expression):
    """Arbre : ("OR", [..]) | ("AND", [..]) | ("ID", identifiant, exception|None)."""
    jetons = lexer_spdx(expression)
    pos = 0

    def voir():
        return jetons[pos] if pos < len(jetons) else None

    def prendre():
        nonlocal pos
        if pos >= len(jetons):
            raise ValueError("expression tronquée")
        pos += 1
        return jetons[pos - 1]

    def primaire():
        jeton = prendre()
        if jeton == "(":
            noeud = ou()
            if prendre() != ")":
                raise ValueError("parenthèse non fermée")
            return noeud
        if jeton in ("AND", "OR", "WITH", ")"):
            raise ValueError(f"jeton inattendu {jeton}")
        exception = None
        if voir() == "WITH":
            prendre()
            exception = prendre()
        return ("ID", jeton, exception)

    def et():
        termes = [primaire()]
        while voir() == "AND":
            prendre()
            termes.append(primaire())
        return termes[0] if len(termes) == 1 else ("AND", termes)

    def ou():
        termes = [et()]
        while voir() == "OR":
            prendre()
            termes.append(et())
        return termes[0] if len(termes) == 1 else ("OR", termes)

    arbre = ou()
    if pos != len(jetons):
        raise ValueError("jetons en trop")
    return arbre


def feuilles(arbre):
    if arbre[0] == "ID":
        return [arbre]
    return [f for sous in arbre[1] for f in feuilles(sous)]


def texte_feuille(feuille):
    return feuille[1] + (f" WITH {feuille[2]}" if feuille[2] else "")


def rendre(arbre, parent=None):
    if arbre[0] == "ID":
        return texte_feuille(arbre)
    sep = f" {arbre[0]} "
    corps = sep.join(rendre(s, arbre[0]) for s in arbre[1])
    return f"({corps})" if parent is not None and parent != arbre[0] else corps


def rang_feuille(feuille):
    ident, exception = feuille[1], feuille[2]
    if ident in PREFERENCE:
        rang = PREFERENCE.index(ident)
    elif est_copyleft(ident):
        rang = 1000
    else:
        rang = 500
    return rang + (0.5 if exception else 0)


def choisir(arbre, familles_textes):
    """Rend (arbre retenu, clé de tri). Clé : (copyleft, textes manquants, rang, 0)."""
    if arbre[0] == "ID":
        manque = 0 if famille(arbre[1]) in familles_textes else 1
        if arbre[2] and arbre[2] not in familles_textes:
            manque += 1
        return arbre, (1 if est_copyleft(arbre[1]) else 0, manque, rang_feuille(arbre))
    if arbre[0] == "AND":
        choisis = [choisir(s, familles_textes) for s in arbre[1]]
        cle = (max(c[1][0] for c in choisis), sum(c[1][1] for c in choisis),
               max(c[1][2] for c in choisis))
        return ("AND", [c[0] for c in choisis]), cle
    meilleurs = [(choisir(s, familles_textes), i) for i, s in enumerate(arbre[1])]
    (retenu, cle), _ = min(meilleurs, key=lambda m: (m[0][1], m[1]))
    return retenu, cle


# ----------------------------------------------------------------------------------------------
# Entrées : Cargo.lock, cargo tree, registre
# ----------------------------------------------------------------------------------------------

def lire_cargo_lock(racine):
    chemin = racine / "Cargo.lock"
    try:
        octets = chemin.read_bytes()
        donnees = tomllib.loads(octets.decode("utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise Erreur(f"Cargo.lock illisible : {exc.__class__.__name__}") from None
    paquets = {}
    for p in donnees.get("package", []):
        paquets[(p["name"], p["version"])] = {"source": p.get("source"),
                                              "checksum": p.get("checksum")}
    return sha256_octets(octets), paquets


def lancer_cargo_tree(cargo, racine, paquet, cible, remplacements):
    args = ["tree", "-e", "normal", "--offline", "--locked", "-p", paquet, "--target", cible,
            "--prefix", "depth", "--no-dedupe"]
    code, sortie, erreur = executer([cargo] + args, racine)
    commande = "cargo " + " ".join(args)
    if code != 0:
        lignes = [l for l in erreur.splitlines()
                  if l.strip() and "Blocking waiting for file lock" not in l]
        premiere = next(iter(lignes), "erreur inconnue")
        return commande, None, masquer(premiere, remplacements)
    return commande, sortie, None


def lancer_fonctionnalites(cargo, racine, paquet, cible, nom, version):
    """Fonctionnalités activées de nom@version dans l'arbre de paquet pour cible (liste triée),
    lues par `cargo tree -e normal,features -i`. Rend (commande, liste ou None si échec)."""
    args = ["tree", "-e", "normal,features", "--offline", "--locked", "-p", paquet, "--target",
            cible, "-i", f"{nom}@{version}", "--prefix", "none"]
    code, sortie, _ = executer([cargo] + args, racine)
    commande = "cargo " + " ".join(args)
    if code != 0:
        return commande, None
    motif = re.compile(r'^' + re.escape(nom) + r' feature "([^"]+)"')
    actives = sorted({m.group(1) for l in sortie.splitlines() if (m := motif.match(l.strip()))})
    return commande, actives


def analyser_arbre(sortie, verrou):
    """Rend {(nom, version): {"lie": bool, "macro": bool}} et la racine."""
    pile = []  # (profondeur, est_macro_ou_sous_macro)
    noeuds = {}
    racine = None
    for ligne in sortie.splitlines():
        if not ligne.strip():
            continue
        m = LIGNE_ARBRE.match(ligne.strip())
        if not m:
            raise Erreur(f"ligne de cargo tree non reconnue : {ligne[:80]!r}")
        profondeur, nom, version, reste = int(m.group(1)), m.group(2), m.group(3), m.group(4)
        macro = "(proc-macro)" in reste
        while pile and pile[-1][0] >= profondeur:
            pile.pop()
        sous_macro = (pile[-1][1] if pile else False) or macro
        pile.append((profondeur, sous_macro))
        cle = (nom, version)
        if cle not in verrou:
            raise Erreur(f"{nom} {version} figure dans cargo tree mais pas dans Cargo.lock")
        if profondeur == 0:
            racine = cle
            continue
        n = noeuds.setdefault(cle, {"lie": False, "macro": False})
        n["macro"] = n["macro"] or macro
        if not sous_macro:
            n["lie"] = True
    return racine, noeuds


def verifier_registre(cargo_home):
    base = Path(cargo_home) / "registry"
    if not (base / "cache").is_dir() and not (base / "src").is_dir():
        raise Erreur("registre cargo local introuvable (CARGO_HOME/registry) : charger "
                     "l'environnement par « source tools/env.sh »")


class Fichiers:
    """Fichiers ordinaires d'un composant, par chemin relatif POSIX : lus dans l'archive .crate
    du cache (après contrôle de son SHA-256) ou, à défaut, dans le dossier extrait."""

    def __init__(self, noms, lecteur):
        self.noms = sorted(noms)
        self.ensemble = set(noms)
        self._lecteur = lecteur

    def lire(self, rel):
        return self._lecteur(rel)


def ouvrir_composant(cargo_home, nom, version, checksum):
    """Rend (état de l'archive, Fichiers). Erreur si l'archive n'a pas l'empreinte attendue ou
    si le composant est absent du registre local."""
    registre = Path(cargo_home) / "registry"
    archives = sorted(registre.glob(f"cache/*/{nom}-{version}.crate"))
    if archives:
        octets = archives[0].read_bytes()
        if checksum and sha256_octets(octets) != checksum:
            raise Erreur(f"archive de {nom} {version} : SHA-256 différent de celui du Cargo.lock")
        etat = "conforme (fichiers lus dans l'archive .crate vérifiée)" if checksum else \
            "sans empreinte dans Cargo.lock (fichiers lus dans l'archive .crate)"
        try:
            brut = gzip.decompress(octets)
            tar = tarfile.open(fileobj=io.BytesIO(brut), mode="r:")
            membres = tar.getmembers()
        except (OSError, EOFError, tarfile.TarError) as exc:
            raise Erreur(f"archive de {nom} {version} illisible : {exc}") from None
        prefixe = f"{nom}-{version}/"
        table = {m.name[len(prefixe):]: m for m in membres
                 if m.isfile() and m.name.startswith(prefixe) and len(m.name) > len(prefixe)}
        return etat, Fichiers(table, lambda rel: tar.extractfile(table[rel]).read())
    dossiers = sorted(registre.glob(f"src/*/{nom}-{version}"))
    if not dossiers or not dossiers[0].is_dir():
        raise Erreur(f"{nom} {version} absent du registre local (hors ligne)")
    dossier = dossiers[0]
    table = {p.relative_to(dossier).as_posix(): p for p in dossier.rglob("*") if p.is_file()}
    table.pop(".cargo-ok", None)
    return ("ARCHIVE .crate ABSENTE du cache : fichiers lus dans le dossier extrait, contenu non "
            "vérifié"), Fichiers(table, lambda rel: table[rel].read_bytes())


def textes_au_commit(nom, version, fichiers):
    """Textes repris au dépôt d'origine (table TEXTES_AU_COMMIT) : {nom affiché : octets}. Erreur si un
    fichier ou le commit d'origine ne sont pas ceux de la table."""
    amont = TEXTES_AU_COMMIT.get((nom, version))
    if amont is None:
        return {}
    try:
        commit = json.loads(fichiers.lire(".cargo_vcs_info.json"))["git"]["sha1"]
    except (KeyError, OSError, TypeError, ValueError):
        commit = None
    if commit != amont["commit"]:
        raise Erreur(f"licence amont de {nom} {version} : l'archive ne vient pas du commit de la "
                     "table")
    textes = {}
    for chemin, fichier, empreinte in amont["textes"]:
        try:
            octets = (Path(__file__).resolve().parent / "licences_amont" / fichier).read_bytes()
        except OSError as exc:
            raise Erreur(f"tools/licences_amont/{fichier} illisible : {exc.strerror}") from None
        if sha256_octets(octets) != empreinte:
            raise Erreur(f"tools/licences_amont/{fichier} : SHA-256 différent de la table")
        textes[f"{chemin} du dépôt {amont['depot']}, commit {commit[:12]}, absent de l'archive"] = (
            octets)
    return textes


def lire_licence_amont(fichier):
    """Texte de tools/licences_amont, dont l'empreinte doit être celle relevée chez l'auteur."""
    try:
        octets = (Path(__file__).resolve().parent / "licences_amont" / fichier).read_bytes()
    except OSError:
        raise Erreur(f"tools/licences_amont/{fichier} illisible") from None
    if sha256_octets(octets) != LICENCES_AMONT[fichier]:
        raise Erreur(f"tools/licences_amont/{fichier} : empreinte différente de celle relevée chez "
                     "l'auteur")
    return normaliser_texte(octets)[0]


def lire_composant(cargo_home, nom, version, info_verrou):
    """Licence déclarée, textes, choix et points d'attention d'un composant du registre."""
    comp = {"nom": nom, "version": version, "source": info_verrou["source"] or "chemin",
            "licence_declaree": None, "license_file": None, "licence_retenue": None,
            "choix": None, "fichiers": [], "non_reproduits": [], "autres_fichiers": [],
            "attention": [], "archive": None, "sources_mentions_droits": []}
    source = info_verrou["source"] or ""
    if not source.startswith("registry+"):
        comp["attention"].append("source hors registre crates.io : licence non lue")
        return comp, {}
    comp["archive"], fichiers = ouvrir_composant(cargo_home, nom, version,
                                                 info_verrou["checksum"])
    if comp["archive"].startswith("ARCHIVE"):
        comp["attention"].append("archive .crate absente du cache : contenu lu non vérifié")
    if nom in REMARQUES:
        version_vue, remarques = REMARQUES[nom]
        if version_vue == version:
            comp["attention"].extend(remarques)
        else:
            comp["attention"].append(f"remarques manuelles établies pour la version {version_vue} "
                                     "(table REMARQUES) : à revoir pour cette version")
    if "Cargo.toml" not in fichiers.ensemble:
        raise Erreur(f"Cargo.toml de {nom} {version} absent")
    try:
        manifeste = tomllib.loads(fichiers.lire("Cargo.toml").decode("utf-8"))
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise Erreur(f"Cargo.toml de {nom} {version} illisible : {exc}") from None
    pkg = manifeste.get("package", {})
    comp["licence_declaree"] = pkg.get("license")
    comp["license_file"] = pkg.get("license-file")

    # Fichiers de licence : racine, dossier LICENSES/, license-file, complément connu.
    candidats = set()
    for rel in fichiers.noms:
        parties = rel.split("/")
        if len(parties) == 1 and FICHIER_LICENCE.match(parties[0]):
            candidats.add(rel)
        elif len(parties) == 2 and parties[0].upper() in ("LICENSES", "LICENSE", "LICENCES"):
            candidats.add(rel)
    if comp["license_file"]:
        candidats.add(comp["license_file"].replace("\\", "/"))
    for rel in (*COMPLEMENTS.get(nom, ()), *COMPLEMENTS_PAR_CIBLE.get(nom, ())):
        if rel in fichiers.ensemble:
            candidats.add(rel)
        else:
            comp["attention"].append(f"fichier complémentaire attendu absent : {rel}")
    textes = {}
    for rel in sorted(candidats):
        if rel not in fichiers.ensemble:
            comp["attention"].append(f"fichier de licence déclaré absent : {rel}")
            continue
        texte, repli = normaliser_texte(fichiers.lire(rel))
        if repli:
            comp["attention"].append(f"{rel} : texte non UTF-8, lu en Latin-1")
        textes[rel] = texte
    if (nom, version) in TEXTES_AMONT:
        if textes:
            raise Erreur(f"{nom} {version} : l'archive a un fichier de licence, l'entrée de "
                         "TEXTES_AMONT est de trop")
        joints, provenance = TEXTES_AMONT[(nom, version)]
        for fichier, rel in joints:
            textes[rel] = lire_licence_amont(fichier)
        comp["attention"].append(f"aucun fichier de licence dans l'archive du composant ; {provenance}")
    for rel, octets in textes_au_commit(nom, version, fichiers).items():
        textes[rel] = normaliser_texte(octets)[0]
    # Autres fichiers dont le nom évoque une licence, non reproduits : à examiner. Sources
    # portant une mention de droits d'auteur ou un identifiant SPDX : relevées, non examinées.
    for rel in fichiers.noms:
        if rel in candidats:
            continue
        chemin = PurePosixPath(rel)
        suffixe = chemin.suffix.lower()
        if suffixe not in EXT_CODE and AUTRE_LICENCE.search(chemin.name):
            comp["autres_fichiers"].append(rel)
        if suffixe in EXT_SOURCES and MENTION_DROITS.search(fichiers.lire(rel)):
            comp["sources_mentions_droits"].append(rel)

    # Familles reconnues. Les fichiers complémentaires (licences de ressources embarquées,
    # polices) ne comptent que pour les licences de police : un texte MIT de police ne vaut pas
    # texte de la licence du code du composant.
    familles_textes = set()
    familles_par_fichier = {}
    complements = {*COMPLEMENTS.get(nom, ()), *COMPLEMENTS_PAR_CIBLE.get(nom, ())}
    for rel, texte in textes.items():
        fam = familles_detectees(texte)
        familles_par_fichier[rel] = fam
        familles_textes |= fam if rel not in complements else (fam & POLICES)
        for police in sorted(fam & set(CONDITIONS_POLICE)):
            comp["attention"].append(f"{rel} : {CONDITIONS_POLICE[police]}")

    # Expression déclarée, choix.
    expr = comp["licence_declaree"]
    retenues = set()
    if expr is None:
        if comp["license_file"]:
            comp["attention"].append("licence non SPDX (champ license-file seul) : texte à "
                                     "examiner")
            comp["licence_retenue"] = f"voir {comp['license_file']}"
        else:
            comp["attention"].append("AUCUNE LICENCE DÉCLARÉE")
    else:
        try:
            arbre = analyser_spdx(expr)
        except ValueError as exc:
            arbre = None
            comp["attention"].append(f"expression de licence non analysable ({exc})")
            comp["licence_retenue"] = expr
        if arbre is not None:
            toutes = feuilles(arbre)
            retenu, cle = choisir(arbre, familles_textes)
            comp["licence_retenue"] = rendre(retenu)
            garde = feuilles(retenu)
            retenues = {famille(f[1]) for f in garde} | {f[2] for f in garde if f[2]}
            if arbre[0] == "OR" or any(n[0] == "OR" for n in _sous_arbres(arbre)):
                comp["choix"] = (f"{rendre(retenu)} retenue parmi « {expr} » "
                                 "(règle de choix de l'en-tête)")
            for f in toutes:
                ident = f[1]
                if est_copyleft(ident):
                    if f in garde:
                        comp["attention"].append(f"COPYLEFT RETENU : {ident}")
                    else:
                        comp["attention"].append(f"copyleft en alternative, écarté : {ident}")
                elif ident not in PREFERENCE:
                    comp["attention"].append(f"licence non reconnue par l'outil : {ident}")
                if f[2] and f[2] not in EXCEPTIONS:
                    comp["attention"].append(f"exception non reconnue : {f[2]}")
            for f in garde:
                if f[1] in POLICES:
                    comp["attention"].append(f"licence de police retenue : {f[1]} (texte à "
                                             "joindre ; conditions propres aux polices)")
                if f[1] == "Unicode-3.0":
                    comp["attention"].append("Unicode-3.0 : notice Unicode à joindre")
            manquants = sorted({texte_feuille(f) for f in garde
                                if famille(f[1]) not in familles_textes})
            if manquants:
                cause = ("aucun fichier de licence dans l'archive du composant" if not textes
                         else "texte absent des fichiers de licence du composant")
                comp["attention"].append(f"TEXTE MANQUANT pour {', '.join(manquants)} : {cause} ; "
                                         "à reprendre à la source amont (dépôt du projet, "
                                         "étiquette de la version)")
    if not textes and not any(a.startswith("TEXTE MANQUANT") for a in comp["attention"]):
        comp["attention"].append("TEXTE MANQUANT : aucun fichier de licence dans l'archive du "
                                 "composant")

    # Textes reproduits ou non.
    for rel in sorted(textes):
        fam = familles_par_fichier[rel]
        copyleft_seul = fam and all(f in ("GPL", "LGPL", "AGPL", "MPL") for f in fam)
        if copyleft_seul and not (fam & retenues):
            comp["non_reproduits"].append(f"{rel} (branche à copyleft écartée : "
                                          f"{', '.join(sorted(fam))})")
            del textes[rel]
            continue
        comp["fichiers"].append({"fichier": rel,
                                 "familles_reconnues": sorted(fam),
                                 "id": "T-" + sha256_octets(textes[rel].encode())[:12]})
    comp["attention"] = sorted(set(comp["attention"]))
    return comp, textes


def _sous_arbres(arbre):
    if arbre[0] == "ID":
        return []
    return [s for s in arbre[1]] + [t for s in arbre[1] for t in _sous_arbres(s)]


# ----------------------------------------------------------------------------------------------
# Chaîne Rust, Android, SBOM
# ----------------------------------------------------------------------------------------------

def lire_chaine_rust(rustc, racine, cibles):
    info = {"rustc": None, "copyright_library_sha256": None, "copyright_library_octets": None,
            "cibles_std_installees": {}, "etat": None}
    code, sortie, _ = executer([rustc, "-vV"], racine)
    if code != 0:
        info["etat"] = "NOT RUN (rustc en échec)"
        return info
    for ligne in sortie.splitlines():
        if ligne.startswith("release:"):
            info["rustc"] = ligne.split(":", 1)[1].strip()
    code, sortie, _ = executer([rustc, "--print", "sysroot"], racine)
    if code != 0:
        info["etat"] = "NOT RUN (sysroot introuvable)"
        return info
    sysroot = Path(sortie.strip())
    fichier = sysroot / "share" / "doc" / "rust" / "COPYRIGHT-library.html"
    if fichier.is_file():
        octets = fichier.read_bytes()
        info["copyright_library_sha256"] = sha256_octets(octets)
        info["copyright_library_octets"] = len(octets)
    for cible in sorted(cibles):
        info["cibles_std_installees"][cible] = (sysroot / "lib" / "rustlib" / cible / "lib"
                                                ).is_dir()
    info["etat"] = "lu"
    return info


def lire_android(racine):
    base = racine / "apps" / "android"
    res = {"catalogue": "apps/android/gradle/libs.versions.toml", "commentaire_catalogue": [],
           "bibliotheques": [], "plugins": [], "wrapper": {}, "verification_metadata": None,
           "verrous_gradle": [], "etat": "NOT RUN : artefacts Gradle non résolus (Gradle non "
           "lancé) ; licences des POM non lues"}
    chemin = base / "gradle" / "libs.versions.toml"
    try:
        brut = chemin.read_text(encoding="utf-8")
        cat = tomllib.loads(brut)
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        raise Erreur(f"catalogue Gradle illisible : {exc.__class__.__name__}") from None
    for ligne in brut.replace("\r\n", "\n").split("\n"):
        if ligne.startswith("#"):
            res["commentaire_catalogue"].append(ligne.lstrip("# ").rstrip())
        elif ligne.strip():
            break
    versions = cat.get("versions", {})
    usages = {}
    gradle = base / "app" / "build.gradle.kts"
    try:
        texte = gradle.read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        raise Erreur(f"apps/android/app/build.gradle.kts illisible : {exc.__class__.__name__}"
                     ) from None
    for m in re.finditer(r"^\s*(\w+)\(\s*(platform\()?libs\.([\w.]+)", texte, re.M):
        cle = m.group(3).replace(".", "-")
        usages.setdefault(cle, set()).add(m.group(1) + (" (platform)" if m.group(2) else ""))
    for m in re.finditer(r"^\s*(\w+)\(\s*\"([^\"]+:[^\"]+)\"", texte, re.M):
        usages.setdefault(m.group(2), set()).add(m.group(1))
    bom = None
    for cle, lib in sorted(cat.get("libraries", {}).items()):
        if isinstance(lib, str):
            groupe, nom, version = (lib.split(":") + [None])[:3]
        else:
            groupe, nom = lib.get("group"), lib.get("name")
            if "module" in lib:
                groupe, nom = lib["module"].split(":")
            v = lib.get("version")
            version = versions.get(v["ref"]) if isinstance(v, dict) else v
        usage = sorted(usages.get(cle, ()))
        if usage and any("platform" in u for u in usage):
            bom = f"{groupe}:{nom}:{version}"
        res["bibliotheques"].append({"alias": cle, "coordonnees": f"{groupe}:{nom}",
                                     "version": version, "usage": usage})
    for b in res["bibliotheques"]:
        if b["version"] is None:
            b["version"] = (f"fixée par la nomenclature {bom} (NON RÉSOLU sans Gradle)" if bom
                            else "NON DÉCLARÉE")
        if not b["usage"]:
            b["portee"] = "déclarée au catalogue, non utilisée par app/build.gradle.kts"
        elif any("platform" in u for u in b["usage"]):
            b["portee"] = "nomenclature de versions (alignement, aucun code embarqué)"
        elif all(u.startswith(("test", "androidTest")) for u in b["usage"]):
            b["portee"] = "tests seulement (absente de l'APK)"
        else:
            b["portee"] = "APK"
    for cle, plug in sorted(cat.get("plugins", {}).items()):
        v = plug.get("version")
        version = versions.get(v["ref"]) if isinstance(v, dict) else v
        res["plugins"].append({"alias": cle, "id": plug.get("id"), "version": version,
                               "portee": "construction seulement (non embarqué dans l'APK)"})
    props = base / "gradle" / "wrapper" / "gradle-wrapper.properties"
    try:
        lignes_props = props.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeDecodeError) as exc:
        raise Erreur("apps/android/gradle/wrapper/gradle-wrapper.properties illisible : "
                     f"{exc.__class__.__name__}") from None
    for ligne in lignes_props:
        if ligne.startswith(("distributionUrl", "distributionSha256Sum")):
            k, v = ligne.split("=", 1)
            res["wrapper"][k] = v.replace("\\:", ":")
    jar = base / "gradle" / "wrapper" / "gradle-wrapper.jar"
    if jar.is_file():
        res["wrapper"]["gradle-wrapper.jar_sha256"] = sha256_octets(jar.read_bytes())
    vm = base / "gradle" / "verification-metadata.xml"
    res["verification_metadata"] = "présent" if vm.is_file() else "absent"
    for f in sorted(base.rglob("*.lockfile")):
        rel = f.relative_to(racine).as_posix()
        if "/build/" not in rel and "/.gradle/" not in rel:
            res["verrous_gradle"].append(rel)
    return res


def lire_sbom(racine):
    chemin = racine / "docs" / "SBOM.md"
    try:
        octets = chemin.read_bytes()
    except OSError:
        return None
    try:
        texte = octets.decode("utf-8").replace("\r\n", "\n")
    except UnicodeDecodeError:
        raise Erreur("docs/SBOM.md : texte non UTF-8") from None
    debut = texte.find("## Annexe A")
    if debut < 0:
        raise Erreur("docs/SBOM.md : section « ## Annexe A » introuvable")
    fin = texte.find("## Annexe B", debut)
    if fin < 0:
        fin = len(texte)
    lignes = {}
    for ligne in texte[debut:fin].split("\n"):
        m = re.match(r"^\| ([^|\s]+) \| ([^|\s]+) \| ([^|]+?) \| ([^|]+?) \|([^|]*)\|$", ligne)
        if not m or m.group(1) in ("Paquet", "---"):
            continue
        lignes[(m.group(1), m.group(2))] = {
            "licence": m.group(3).strip(),
            "presence": {p.strip() for p in m.group(4).split(",")},
            "macro": "macro" in m.group(5)}
    return {"sha256": sha256_octets(octets), "lignes": lignes}


# ----------------------------------------------------------------------------------------------
# Rédaction
# ----------------------------------------------------------------------------------------------

def note_conditionnelle(res, cle):
    """Effet des fonctionnalités sur le contenu compilé d'un composant (table CONDITIONNELS),
    pour un produit ; None si le composant n'est pas concerné."""
    regle = CONDITIONNELS.get(cle[0])
    if regle is None or cle not in res["conditionnels"]:
        return None
    par_cible = res["conditionnels"][cle]
    if any(v is None for v in par_cible.values()):
        return ("NOT RUN : cargo tree -e normal,features en échec pour au moins une cible ; "
                "contenu compilé non déterminé, tous les textes sont reproduits")
    etats = {regle["fonctionnalite"] in v for v in par_cible.values()}
    if len(etats) > 1:
        return ("fonctionnalité " + regle["fonctionnalite"] + " activée pour une partie des "
                "cibles seulement : " + " ; ".join(
                    f"{c} : {'activée' if regle['fonctionnalite'] in v else 'non activée'}"
                    for c, v in sorted(par_cible.items())))
    actives = sorted({f for v in par_cible.values() for f in v})
    texte = regle["si_active"] if etats.pop() else regle["si_inactive"]
    return (f"{texte} (cargo tree -e normal,features : fonctionnalités activées de {cle[0]} : "
            + (", ".join(actives) or "aucune") + ")")


def vue_produit(c, cibles):
    """Fiche d'un composant pour un produit : sans les textes des modules qu'aucune de ses cibles
    ne compile (table COMPLEMENTS_PAR_CIBLE), alors rangés avec les fichiers non reproduits."""
    hors = {rel for rel, pour in COMPLEMENTS_PAR_CIBLE.get(c["nom"], {}).items()
            if not set(pour) & set(cibles)}
    ecartes = sorted(f["fichier"] for f in c["fichiers"] if f["fichier"] in hors)
    if not ecartes:
        return c
    return {**c, "fichiers": [f for f in c["fichiers"] if f["fichier"] not in hors],
            "autres_fichiers": sorted(c["autres_fichiers"] + ecartes)}


def bloc_composant(c, produits_de=None, cibles_de=None, cibles_produit=None, notes=()):
    l = [f"- {c['nom']} {c['version']}"]
    l.append(f"  Licence déclarée : {c['licence_declaree'] or 'aucune'}"
             + (f" ; license-file : {c['license_file']}" if c["license_file"] else ""))
    l.append(f"  Licence retenue : {c['licence_retenue'] or 'aucune'}")
    if c["choix"]:
        l.append(f"  Choix consigné : {c['choix']}")
    if c["fichiers"]:
        l.append("  Textes : " + " ; ".join(f"{f['id']} ({f['fichier']})" for f in c["fichiers"]))
    else:
        l.append("  Textes : AUCUN dans l'archive du composant")
    for n in c["non_reproduits"]:
        l.append(f"  Non reproduit : {n}")
    if c["autres_fichiers"]:
        l.append("  Autres fichiers évoquant une licence (non reproduits, à examiner) : "
                 + ", ".join(c["autres_fichiers"]))
    for a in c["attention"]:
        l.append(f"  Attention : {a}")
    for n in notes:
        l.append(f"  Compilation conditionnelle : {n}")
    if c.get("sources_mentions_droits"):
        l.append(f"  Mentions dans les sources : {len(c['sources_mentions_droits'])} fichier(s) "
                 "de code portant une mention de droits d'auteur ou un identifiant SPDX (liste "
                 "dans inventaire.json, non examinés un à un)")
    if produits_de is not None:
        l.append("  Produits : " + ", ".join(produits_de))
    if cibles_de is not None and cibles_produit and len(cibles_produit) > 1:
        l.append("  Cibles : " + ", ".join(cibles_de))
    return l


def compte_par(valeurs):
    res = {}
    for v in valeurs:
        res[v] = res.get(v, 0) + 1
    return dict(sorted(res.items(), key=lambda kv: (-kv[1], kv[0])))


def section_textes(cles, composants, textes_par_id):
    l = []
    ids = {}
    for cle in cles:
        c = composants[cle]
        for f in c["fichiers"]:
            ids.setdefault(f["id"], []).append(f"{c['nom']} {c['version']} ({f['fichier']})")
    for tid in sorted(ids):
        l.append("")
        l.append("=" * 100)
        l.append(f"{tid}")
        l.append("Composants : " + " ; ".join(ids[tid]))
        fam = familles_detectees(textes_par_id[tid])
        l.append("Licences reconnues (heuristique) : " + (", ".join(sorted(fam)) or "aucune"))
        l.append("-" * 100)
        l.extend(textes_par_id[tid].rstrip("\n").split("\n"))
    return l, len(ids)


def pour_publication(c, composants):
    """Fiche d'un composant pour un avis publié : textes voisins joints, points d'attention résolus."""
    c = {**c, "fichiers": list(c["fichiers"]), "attention": []}
    voisin = TEXTES_VOISINS.get((c["nom"], c["version"]))
    if voisin and not c["fichiers"]:
        (nom, version), fichier, projet = voisin
        f = next(x for x in composants[(nom, version)]["fichiers"] if x["fichier"] == fichier)
        c["fichiers"].append({**f, "fichier": f"{fichier} de {nom} {version}, même organisation, {projet}"})
        c["attention"].append(f"l'archive du composant n'a pas de fichier de licence ; texte joint : "
                              f"{fichier} de {nom} {version}, de la même organisation ({projet})")
    if "Unicode-3.0" in (c["licence_retenue"] or ""):
        jointes = [f for f in c["fichiers"] if any("unicode" in x.lower() for x in f["familles_reconnues"])]
        if not jointes:
            raise Erreur(f"{c['nom']} {c['version']} : notice Unicode introuvable")
        c["attention"].append("Unicode-3.0 : notice Unicode jointe, "
                              + ", ".join(f"{f['id']} ({f['fichier']})" for f in jointes))
    return c


def autres_elements(chaine, internes):
    """Ce qui est lié hors de cargo tree, pour l'avis publié d'une bibliothèque Android."""
    if not (chaine["rustc"] and chaine["copyright_library_sha256"]):
        raise Erreur("notices de la bibliothèque standard de Rust absentes de la chaîne")
    l = [f"- Bibliothèque standard Rust (std, core, alloc et leurs dépendances internes) ; chaîne rustc "
         f"{chaine['rustc']}. Ses notices sont jointes à côté de ce fichier : COPYRIGHT-library.html (SHA-256 "
         f"{chaine['copyright_library_sha256']}, {chaine['copyright_library_octets']} octets).",
         "- libunwind (LLVM), liée par le NDK Android : section 8.",
         "- Objets de démarrage de bionic (crtbegin_so.o, crtend_so.o), liés par le NDK Android : section 9.",
         "- Bibliothèques système d'Android (libc, libm, libdl, liblog) : liées dynamiquement, fournies par "
         "l'appareil, non jointes."]
    if any(n == "vq-p0" for n in internes):
        l.append("- Motifs de quatre marqueurs ArUco (DICT_4X4_50, identifiants 0 à 3), produits avec OpenCV 5.0.0 et "
                 "recopiés dans le code du projet. OpenCV est publié sous Apache-2.0, dont le texte est en "
                 "section 7. Cité par prudence.")
    return l


def non_couverts(chaine, cibles, internes, fenetre=True):
    """`fenetre` : faux pour une bibliothèque sans affichage, qui n'emploie ni Vulkan, ni X11, ni les
    cadres graphiques d'Apple."""
    l = []
    if chaine["rustc"]:
        empreinte = chaine["copyright_library_sha256"]
        l.append(f"- Bibliothèque standard Rust (std, core, alloc et leurs dépendances internes), "
                 f"liée à tout binaire Rust ; chaîne rustc {chaine['rustc']}. Ses notices sont "
                 "fournies par la chaîne dans share/doc/rust/COPYRIGHT-library.html"
                 + (f" (SHA-256 {empreinte}, {chaine['copyright_library_octets']} octets) : "
                    "fichier à joindre tel quel au paquet, non reproduit ici."
                    if empreinte else " : fichier ABSENT de la chaîne installée."))
        manquantes = [c for c in cibles if not chaine["cibles_std_installees"].get(c)]
        if manquantes:
            l.append("  Attention : bibliothèque standard non installée, sur le poste qui a engendré ce "
                     "fichier, pour " + ", ".join(manquantes))
    else:
        l.append(f"- Bibliothèque standard Rust : {chaine['etat']}.")
    if any(c.endswith("-windows-msvc") for c in cibles):
        l.append("- Bibliothèques d'exécution et de démarrage de Microsoft Visual C++ liées par "
                 "l'éditeur de liens MSVC (CRT) : hors cargo tree, conditions de redistribution "
                 "à vérifier (NOT RUN).")
    if any(c.endswith("-linux-gnu") for c in cibles):
        l.append("- Bibliothèques du système Linux, fournies par la distribution et non jointes : "
                 "bibliothèque C (glibc) et libgcc_s liées dynamiquement"
                 + (" ; Vulkan, X11 (libX11, libX11-xcb, libxcb, libXcursor, libXi), xkbcommon et "
                    "D-Bus chargées à l'exécution si elles sont là" if fenetre else "")
                 + ". Hors cargo tree, licences non relevées (NOT RUN).")
    if any(c.endswith("-apple-darwin") for c in cibles):
        l.append("- Bibliothèques et cadres du système macOS, fournis par Apple avec le système et "
                 "non joints (" + ("libSystem, libobjc, libiconv, AppKit, Metal, QuartzCore et autres"
                                   if fenetre else "libSystem et autres") + ") : "
                 "liés dynamiquement, hors cargo tree, conditions non relevées (NOT RUN).")
    if any(c.endswith("-linux-android") for c in cibles):
        l.append("- Bibliothèques du NDK Android liées à la .so (libunwind de LLVM, objets de "
                 "démarrage, bibliothèques système dynamiques) : hors cargo tree, à vérifier "
                 "(NOT RUN).")
    for interne in sorted(internes):
        if interne in INCORPORES:
            l.append(f"- Incorporé au code du projet ({interne}) : {INCORPORES[interne]}")
    return l


def rediger_produit(prod, res, composants, textes_par_id, chaine, android):
    publie = prod.get("publie", False)
    if publie:
        composants = {k: pour_publication(c, composants) for k, c in composants.items() if k in res["noeuds"]}
    composants = {k: vue_produit(c, prod["cibles"]) for k, c in composants.items()}
    lies = sorted(k for k, v in res["noeuds"].items() if v["lie"] and k not in res["internes"])
    compil = sorted(k for k, v in res["noeuds"].items()
                    if not v["lie"] and k not in res["internes"])
    l = [f"THIRD_PARTY_NOTICES : {prod['id']}",
         f"Notices des composants tiers : {prod['titre']}.",
         f"Engendré par tools/third_party_notices.py (format {FORMAT}) ; ne pas modifier à la "
         "main.",
         f"Cargo.lock (SHA-256) : {res['cargo_lock']}",
         f"Paquet : {prod['paquet']} {res['version'] or '?'} ; cibles : "
         + ", ".join(prod["cibles"]),
         f"Construction supposée : {prod['construction']}",
         "Commandes (racine du dépôt) :"]
    for cible in prod["cibles"]:
        etat = res["etats"][cible]
        l.append(f"  {res['commandes'][cible]}" + ("" if etat == "ok" else f"  [ÉCHEC : {etat}]"))
    for commande in res["commandes_fonctionnalites"]:
        l.append(f"  {commande}")
    if any(e != "ok" for e in res["etats"].values()):
        if publie:
            raise Erreur(f"{prod['id']} : cargo tree a échoué pour une cible")
        l.append("ATTENTION : liste PARTIELLE, au moins une cible a échoué.")
    l += [*wrap(NOTE_CONSTRUCTION)]
    notes = {k: note_conditionnelle(res, k) for k in res["noeuds"]}
    l += ["", "1. Résumé", "",
          f"Composants tiers liés au binaire : {len(lies)}",
          f"Composants tiers utilisés à la compilation seulement (macros procédurales et ce "
          f"qu'elles seules atteignent), cités par prudence : {len(compil)}",
          "Crates du projet dans l'arbre (licence du projet, hors notices tierces) : "
          + ", ".join(f"{n} {v}" for n, v in sorted(res["internes"])),
          "", "Licences retenues, composants liés :"]
    for lic, n in compte_par(composants[k]["licence_retenue"] or "aucune" for k in lies).items():
        l.append(f"  {n:4d}  {lic}")
    l += ["", "2. Choix consignés", "", *wrap(REGLE_CHOIX), ""]
    choix = [k for k in lies + compil if composants[k]["choix"]]
    l.append(f"{len(choix)} composants à licence à alternative ; le choix figure sur la fiche de "
             "chacun (section 4).")
    attention = [k for k in lies + compil if composants[k]["attention"] or notes.get(k)]
    l += ["", "3. Points d'attention", ""]
    if not attention:
        l.append("Aucun.")
    for k in attention:
        c = composants[k]
        suffixe = "" if k in lies else " (compilation seulement)"
        for a in c["attention"]:
            l.append(f"- {c['nom']} {c['version']}{suffixe} : {a}")
        if notes.get(k):
            l.append(f"- {c['nom']} {c['version']}{suffixe} : compilation conditionnelle : "
                     f"{notes[k]}")
    l += ["", "4. Composants tiers liés au binaire", ""]
    for k in lies:
        l += bloc_composant(composants[k], cibles_de=res["noeuds"][k]["cibles"],
                            cibles_produit=prod["cibles"],
                            notes=[notes[k]] if notes.get(k) else ())
    l += ["", "5. Composants tiers utilisés à la compilation seulement (non liés)", ""]
    if not compil:
        l.append("Aucun.")
    for k in compil:
        l += bloc_composant(composants[k], cibles_de=res["noeuds"][k]["cibles"],
                            cibles_produit=prod["cibles"],
                            notes=[notes[k]] if notes.get(k) else ())
    internes = {n for n, _ in res["internes"]}
    if publie:
        l += ["", "6. Autres éléments liés, hors de l'arbre des dépendances de cargo", ""]
        l += autres_elements(chaine, internes)
    else:
        l += ["", "6. Éléments non couverts par cet outil", ""]
        l += non_couverts(chaine, prod["cibles"], internes, prod.get("fenetre", True))
    if prod["id"] == "libvq_ffi-android":
        l += ["- Application Android (APK) : dépendances Java et Kotlin (artefacts Gradle) : "
              f"{android['etat']}. Déclarées par le dépôt (apps/android) :"]
        for b in android["bibliotheques"]:
            l.append(f"    {b['coordonnees']} {b['version']} : {b['portee']}")
    l += ["", "7. Textes de licence", ""]
    textes, n = section_textes(lies + compil, composants, textes_par_id)
    l.append(f"{n} textes distincts (identifiant = 12 premiers chiffres hexadécimaux du SHA-256 "
             "du texte normalisé : fins de ligne LF, espaces de fin de ligne retirés).")
    l += textes
    if publie:
        x, y = NDK_LLVM, NDK_BIONIC
        l += ["", f"8. {x['nom']}, liée par le NDK Android", "",
              *wrap(f"Bibliothèque statique {x['bibliotheque']} du NDK {x['ndk']}, liée aux deux "
                    f"architectures. Avis reproduit en entier (espaces de fin de ligne retirés) : fichier "
                    f"{x['source']} de ce NDK (SHA-256 {LICENCES_AMONT[x['fichier']]})."), "",
              "[Ligne ajoutée par VORQALUX, hors du texte de la licence] Composant couvert ici : libunwind, "
              "bibliothèque du projet LLVM.",
              "-" * 100, *lire_licence_amont(x["fichier"]).rstrip("\n").split("\n"),
              "", "9. Objets de démarrage de bionic, liés par le NDK Android", "",
              *wrap(f"Avis BSD dont The Android Open Source Project est le seul titulaire, les {y['blocs']} du fichier "
                    f"{y['source']} de ce NDK (SHA-256 {y['sha256']}), qui ne les range pas par objet."), "",
              "[Ligne ajoutée par VORQALUX, hors du texte de la licence] Composant couvert ici : crtbegin_so.o et "
              "crtend_so.o.",
              "-" * 100, *lire_licence_amont(y["fichier"]).rstrip("\n").split("\n")]
        # Nos phrases seulement : un texte de licence peut employer ces mots.
        for ligne in l[:l.index("7. Textes de licence")]:
            if INACHEVE.search(ligne):
                raise Erreur(f"{prod['id']} : avis publié inachevé : {ligne}")
    return "\n".join(l) + "\n"


def wrap(texte, largeur=100):
    mots, lignes, courante = texte.split(), [], ""
    for mot in mots:
        # Ponctuation haute et guillemet fermant : jamais en début de ligne.
        if courante and len(courante) + 1 + len(mot) > largeur and mot not in (":", ";", "»",
                                                                               "?", "!"):
            lignes.append(courante)
            courante = mot
        else:
            courante = f"{courante} {mot}" if courante else mot
    if courante:
        lignes.append(courante)
    return lignes


def rediger_global(resultats, composants, textes_par_id, chaine, android, cargo_lock):
    presence = {}
    for prod in PRODUITS:
        for k, v in resultats[prod["id"]]["noeuds"].items():
            if k in resultats[prod["id"]]["internes"]:
                continue
            presence.setdefault(k, []).append(prod["id"] + ("" if v["lie"] else " (compilation)"))
    cles = sorted(presence)
    toutes_cibles = sorted({c for p in PRODUITS for c in p["cibles"]})
    l = ["THIRD_PARTY_NOTICES : global",
         "Notices des composants tiers de l'ensemble des produits, livrés ou préparés : "
         + " ; ".join(p["id"] for p in PRODUITS) + ".",
         f"Engendré par tools/third_party_notices.py (format {FORMAT}) ; ne pas modifier à la "
         "main.", f"Cargo.lock (SHA-256) : {cargo_lock}", "",
         "1. Résumé", "",
         f"Composants tiers distincts, tous produits : {len(cles)}"]
    for prod in PRODUITS:
        r = resultats[prod["id"]]
        n_lie = sum(1 for k, v in r["noeuds"].items() if v["lie"] and k not in r["internes"])
        n_c = sum(1 for k, v in r["noeuds"].items() if not v["lie"] and k not in r["internes"])
        l.append(f"  {prod['id']} : {n_lie} liés, {n_c} à la compilation seulement "
                 f"(fichier {prod['fichier']})")
    l += ["", *wrap(NOTE_CONSTRUCTION), "", *wrap(REGLE_CHOIX), "", "2. Points d'attention", ""]
    notes = {}
    for prod in PRODUITS:
        for k in resultats[prod["id"]]["noeuds"]:
            n = note_conditionnelle(resultats[prod["id"]], k)
            if n:
                notes.setdefault(k, []).append(f"{prod['id']} : {n}")
    for k in cles:
        lie = any(resultats[p["id"]]["noeuds"].get(k, {}).get("lie") for p in PRODUITS)
        suffixe = "" if lie else " (compilation seulement)"
        for a in composants[k]["attention"]:
            l.append(f"- {k[0]} {k[1]}{suffixe} : {a}")
        for n in notes.get(k, ()):
            l.append(f"- {k[0]} {k[1]}{suffixe} : compilation conditionnelle, {n}")
    l += ["", "3. Composants", ""]
    for k in cles:
        l += bloc_composant(composants[k], produits_de=presence[k], notes=notes.get(k, ()))
    l += ["", "4. Éléments non couverts par cet outil", ""]
    internes = {n for prod in PRODUITS for n, _ in resultats[prod["id"]]["internes"]}
    l += non_couverts(chaine, toutes_cibles, internes)
    l.append("- Application Android (APK) : " + android["etat"] + " (voir inventaire.json).")
    l.append("- Gradle Wrapper (apps/android/gradle/wrapper) : présent dans les sources, non "
             "embarqué dans les binaires ; à citer dans les notices de la distribution des "
             "sources.")
    l += ["", "5. Textes de licence", ""]
    textes, n = section_textes(cles, composants, textes_par_id)
    l.append(f"{n} textes distincts.")
    l += textes
    return "\n".join(l) + "\n"


def confronter_sbom(sbom, resultats, composants):
    if sbom is None:
        return {"etat": "docs/SBOM.md absent"}
    res = {"sbom_sha256": sbom["sha256"], "produits": {}, "licences_differentes": [],
           "macros_differentes": []}
    for prod in PRODUITS:
        if prod["id"] not in SBOM_ETIQUETTES:
            continue
        tag = SBOM_ETIQUETTES[prod["id"]]
        cible = SBOM_CIBLE[prod["id"]]
        r = resultats[prod["id"]]
        nous = {k for k, v in r["noeuds"].items() if cible in v["cibles"]
                and k not in r["internes"]}
        eux = {k for k, v in sbom["lignes"].items() if tag in v["presence"]}
        res["produits"][prod["id"]] = {
            "etiquette_sbom": tag, "cible_comparee": cible,
            "compte_sbom": len(eux), "compte_outil": len(nous),
            "absents_du_sbom": sorted(f"{n} {v}" for n, v in nous - eux),
            "absents_de_l_outil": sorted(f"{n} {v}" for n, v in eux - nous)}
    for k, c in sorted(composants.items()):
        ligne = sbom["lignes"].get(k)
        if ligne is None:
            continue
        if (c["licence_declaree"] or "") != ligne["licence"]:
            res["licences_differentes"].append(f"{k[0]} {k[1]} : outil « "
                                               f"{c['licence_declaree']} », SBOM « "
                                               f"{ligne['licence']} »")
        macro = any(resultats[p["id"]]["noeuds"].get(k, {}).get("macro") for p in PRODUITS)
        if macro != ligne["macro"]:
            res["macros_differentes"].append(f"{k[0]} {k[1]} : outil macro={macro}, "
                                             f"SBOM macro={ligne['macro']}")
    return res


# ----------------------------------------------------------------------------------------------
# Programme
# ----------------------------------------------------------------------------------------------

def engendrer(racine, cargo, rustc, chaine_imposee=None):
    """Rend (sorties, empreinte du Cargo.lock, chaîne Rust lue). `chaine_imposee` : entrées
    propres à la machine reprises de l'inventaire archivé (mode --verifier)."""
    verifier_racine(racine)
    cargo_home = os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")
    verifier_registre(cargo_home)
    remplacements = [(racine, "<racine>"), (Path(cargo_home).resolve(), "<CARGO_HOME>"),
                     (cargo_home, "<CARGO_HOME>"), (Path.home(), "<dossier personnel>")]
    empreinte_avant, verrou = lire_cargo_lock(racine)
    resultats = {}
    for prod in PRODUITS:
        r = {"noeuds": {}, "internes": set(), "commandes": {}, "etats": {}, "version": None,
             "cargo_lock": empreinte_avant, "conditionnels": {}, "commandes_fonctionnalites": []}
        for cible in prod["cibles"]:
            commande, sortie, echec = lancer_cargo_tree(cargo, racine, prod["paquet"], cible,
                                                        remplacements)
            r["commandes"][cible] = commande
            r["etats"][cible] = "ok" if echec is None else echec
            if sortie is None:
                continue
            racine_arbre, noeuds = analyser_arbre(sortie, verrou)
            r["version"] = racine_arbre[1]
            for cle, n in noeuds.items():
                d = r["noeuds"].setdefault(cle, {"lie": False, "macro": False, "cibles": []})
                d["lie"] = d["lie"] or n["lie"]
                d["macro"] = d["macro"] or n["macro"]
                d["cibles"].append(cible)
                if verrou[cle]["source"] is None:
                    r["internes"].add(cle)
                if cle[0] in CONDITIONNELS:
                    commande_f, actives = lancer_fonctionnalites(cargo, racine, prod["paquet"],
                                                                 cible, cle[0], cle[1])
                    r["commandes_fonctionnalites"].append(commande_f)
                    r["conditionnels"].setdefault(cle, {})[cible] = actives
        resultats[prod["id"]] = r
    empreinte_apres, _ = lire_cargo_lock(racine)
    if empreinte_apres != empreinte_avant:
        raise Erreur("le Cargo.lock a changé pendant l'exécution de cargo tree")

    composants, textes_par_id = {}, {}
    externes = sorted({k for r in resultats.values() for k in r["noeuds"]
                       if k not in r["internes"]})
    for cle in externes:
        comp, textes = lire_composant(cargo_home, cle[0], cle[1], verrou[cle])
        composants[cle] = comp
        for f in comp["fichiers"]:
            textes_par_id[f["id"]] = textes[f["fichier"]]

    toutes_cibles = sorted({c for p in PRODUITS for c in p["cibles"]})
    chaine_lue = lire_chaine_rust(rustc, racine, toutes_cibles)
    chaine = chaine_imposee if chaine_imposee is not None else chaine_lue
    android = lire_android(racine)
    sbom = lire_sbom(racine)

    sorties = {}
    for prod in PRODUITS:
        sorties[prod["fichier"]] = rediger_produit(prod, resultats[prod["id"]], composants,
                                                   textes_par_id, chaine, android)
    sorties[GLOBAL] = rediger_global(resultats, composants, textes_par_id, chaine, android,
                                     empreinte_avant)

    inventaire = {
        "format": FORMAT, "cargo_lock_sha256": empreinte_avant,
        "regle_choix": REGLE_CHOIX, "chaine_rust": chaine, "android_gradle": android,
        "confrontation_sbom": confronter_sbom(sbom, resultats, composants),
        "composants": {f"{n} {v}": composants[(n, v)] for n, v in externes},
        "produits": {}}
    for prod in PRODUITS:
        r = resultats[prod["id"]]
        lies = sorted(k for k, v in r["noeuds"].items() if v["lie"] and k not in r["internes"])
        compil = sorted(k for k, v in r["noeuds"].items()
                        if not v["lie"] and k not in r["internes"])
        inventaire["produits"][prod["id"]] = {
            "paquet": prod["paquet"], "version": r["version"], "dossier": prod["dossier"],
            "cibles": list(prod["cibles"]), "fichier_notices": prod["fichier"],
            "commandes": [r["commandes"][c] for c in prod["cibles"]],
            "etats": r["etats"],
            "crates_du_projet": [f"{n} {v}" for n, v in sorted(r["internes"])],
            "composants_lies": [f"{n} {v}" for n, v in lies],
            "compilation_seule": [f"{n} {v}" for n, v in compil],
            "presence_par_cible": {f"{n} {v}": sorted(r["noeuds"][(n, v)]["cibles"])
                                   for n, v in lies + compil},
            "comptes_licence_retenue_lies": compte_par(
                composants[k]["licence_retenue"] or "aucune" for k in lies),
            "comptes_licence_declaree_lies": compte_par(
                composants[k]["licence_declaree"] or "aucune" for k in lies),
            "comptes_licence_retenue_compilation": compte_par(
                composants[k]["licence_retenue"] or "aucune" for k in compil),
            "textes_distincts": len({f["id"] for k in lies + compil
                                     for f in vue_produit(composants[k],
                                                          prod["cibles"])["fichiers"]}),
            "construction_supposee": prod["construction"],
            **({"ndk": {"libunwind": NDK_LLVM, "bionic": NDK_BIONIC}} if prod.get("publie") else {}),
            "commandes_fonctionnalites": list(r["commandes_fonctionnalites"]),
            "fonctionnalites_conditionnelles": {
                f"{n} {v}": {c: a for c, a in sorted(par_cible.items())}
                for (n, v), par_cible in sorted(r["conditionnels"].items())},
            "notes_conditionnelles": {
                f"{n} {v}": note for (n, v) in sorted(r["noeuds"])
                if (note := note_conditionnelle(r, (n, v)))}}
    inventaire["perimetre"] = NOTE_CONSTRUCTION
    sorties[INVENTAIRE] = json.dumps(inventaire, ensure_ascii=False, indent=1,
                                     sort_keys=True) + "\n"
    return sorties, empreinte_avant, chaine_lue


def emplacement(racine, sortie, nom):
    """Fichier d'une sortie : un nom avec dossier part de la racine du dépôt, ou va dans une autre `--sortie`."""
    if "/" not in nom:
        return sortie / nom
    return racine / nom if sortie == racine / SORTIE_DEFAUT else sortie / nom.rsplit("/", 1)[1]


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--racine", default=".")
    ap.add_argument("--sortie", default=SORTIE_DEFAUT)
    ap.add_argument("--cargo", default="cargo")
    ap.add_argument("--rustc", default="rustc")
    ap.add_argument("--verifier", action="store_true")
    ap.add_argument("--strict", action="store_true",
                    help="avec --verifier : un écart de la chaîne Rust rend aussi 1")
    args = ap.parse_args(argv)
    if args.strict and not args.verifier:
        ap.error("--strict ne s'emploie qu'avec --verifier")
    racine = Path(args.racine).resolve()
    sortie = Path(args.sortie)
    if not sortie.is_absolute():
        sortie = racine / sortie
    try:
        if args.verifier:
            archive = sortie / INVENTAIRE
            if not archive.is_file():
                print(f"inventaire archivé absent : {INVENTAIRE}")
                return 1
            try:
                inv = json.loads(archive.read_text(encoding="utf-8"))
                ancien = inv["cargo_lock_sha256"]
                chaine_archivee = inv["chaine_rust"]
                if not isinstance(chaine_archivee, dict):
                    raise ValueError
            except (OSError, ValueError, KeyError, TypeError):
                print("inventaire archivé illisible")
                return 1
            empreinte, _ = lire_cargo_lock(racine)
            ecarts = []
            if ancien != empreinte:
                ecarts.append(f"Cargo.lock : empreinte archivée {ancien[:16]}…, courante "
                              f"{empreinte[:16]}…")
            # Entrées propres à la machine : reprises de l'archive pour la régénération, de
            # sorte que seul un changement du dépôt (Cargo.lock, manifestes, registre, fichiers
            # Gradle, SBOM) fasse un écart ; leur différence est un avertissement.
            sorties, _, chaine_lue = engendrer(racine, args.cargo, args.rustc,
                                               chaine_imposee=chaine_archivee)
            avertissements = [f"chaîne Rust : {k} archivé {chaine_archivee.get(k)!r}, courant "
                              f"{chaine_lue.get(k)!r}"
                              for k in sorted(set(chaine_lue) | set(chaine_archivee))
                              if chaine_lue.get(k) != chaine_archivee.get(k)]
            for nom, contenu in sorted(sorties.items()):
                f = emplacement(racine, sortie, nom)
                if not f.is_file():
                    ecarts.append(f"{nom} : absent")
                elif f.read_bytes() != contenu.encode("utf-8"):
                    ecarts.append(f"{nom} : diffère de la régénération")
            for a in avertissements:
                print(f"AVERTISSEMENT {a}")
            if args.strict:
                ecarts += avertissements
            for e in ecarts:
                print(f"ÉCART {e}")
            print("notices conformes" if not ecarts else f"{len(ecarts)} écart(s)")
            return 1 if ecarts else 0
        sorties, empreinte, _ = engendrer(racine, args.cargo, args.rustc)
        sortie.mkdir(parents=True, exist_ok=True)
        for nom, contenu in sorted(sorties.items()):
            f = emplacement(racine, sortie, nom)
            f.parent.mkdir(parents=True, exist_ok=True)
            f.write_bytes(contenu.encode("utf-8"))
            print(f"écrit {nom} ({len(contenu.encode('utf-8'))} octets, SHA-256 "
                  f"{sha256_octets(contenu.encode('utf-8'))})")
        print(f"Cargo.lock SHA-256 {empreinte}")
        return 0
    except Erreur as exc:
        print(f"erreur : {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
