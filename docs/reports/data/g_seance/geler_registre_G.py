#!/usr/bin/env python3
"""Registre de la séance G : gel et vérification (ARCHITECTURES_plan.md, révision après C0, R-1.3 ;
ADR 0013, révision après C0, Rév. d et e, D-k2, D-k3, D-k7). Sans dépendance (bibliothèque standard).

Usage (depuis la racine du dépôt) :
  python -I -B -X utf8 docs/reports/data/g_seance/geler_registre_G.py --fichiers DOSSIER [--sortie F]
         [--figer] [--tx EXE] [--rx EXE] [--labreplay EXE]
      GEL : engendre gA_12m.bin et gC_512k.bin dans DOSSIER (hors dépôt), calcule toutes les pièces et
      écrit le registre (défaut : registre_G.json à côté de ce script). Sans --figer, le registre est
      PROVISOIRE ; --figer exige un arbre propre sur les chemins suivis (sources des binaires, outils
      du labo, plan, fonction de prédiction, ce dossier, bilan tools/ff1h_croise_bilan.py, scripts de
      géométrie de C0) ET aucune décision ouverte (DECISIONS ci-dessous ; les cinq décisions de la
      relecture du lot G0 sont TRANCHÉES, D1 à D5, prises le 2026-12-06 par délégation du propriétaire,
      avant le gel du registre et avant toute capture de FF1-H : ARCHITECTURES_plan.md R-9, ADR 0013
      Rév. j).
  … --verifier [--registre F] [--fichiers DOSSIER] [--tx EXE] [--rx EXE] [--labreplay EXE]
         [--sans-binaires] [--sans-sources]
      VÉRIFICATION : relit le registre et RECALCULE tout (fichiers engendrés en mémoire, et ceux de
      DOSSIER s'il est donné ; binaires ; fonction de prédiction et sa sortie ; plan et lignes R-5 ;
      table T par la fonction Python ET par `vorqalux-tx` hors écran ; empreinte des sources ;
      commit). Code 0 si tout concorde, 1 au moindre écart (listé), 2 si une entrée est illisible.
      --sans-binaires / --sans-sources : séance FACTICE seulement (doublures), écrit dans la sortie.
  … --engendrer DOSSIER [--registre F]
      n'écrit que les deux fichiers (refus si un fichier existant diffère) ; avec le registre, leurs
      SHA-256 sont comparés (code 1 si écart)
  … --sha256-fichiers [--registre F]
      lignes « <SHA-256>  <nom> » des fichiers du registre (format sha256sum : fichiers_sha256.txt)

Fichiers : générateur du DÉPÔT (tools/ff1h_croise.sh, étape 1) : `random.Random(0xF1C8 ^ graine)`
(Mersenne Twister de CPython), `randbytes` par tranches de 1 Mio ; graines 0x4741 (« GA ») et
0x4743 (« GC »), distinctes de celle des essais croisés (1) pour que gC ne soit pas un préfixe de gA.

Étiquettes : CALCUL (règle unique, points de même cellule), HYPOTHÈSE croisée (règle unique hors du
domaine mesuré), TEST (table T relue dans `vorqalux-tx`). Rien ici n'est une mesure.
"""
import argparse
import hashlib
import importlib.util
import io
import json
import math
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True

ICI = os.path.dirname(os.path.abspath(__file__))
DEPOT = os.path.normpath(os.path.join(ICI, "..", "..", "..", ".."))
REL_PREDICTION = "docs/reports/data/architectures_plan/apres_c0_registre.py"
REL_PLAN = "lab/campaigns/seanceG/plan_G.tsv"
REL_PLAN_MD = "docs/reports/ARCHITECTURES_plan.md"
REL_REGISTRE = "docs/reports/data/g_seance/registre_G.json"
FORMAT = "vorqalux-registre-G-1"
MENTION_PROVISOIRE = ("PROVISOIRE : à regeler après la vérification d'intégration "
                      "(les binaires peuvent encore changer)")
# Chemins dont le contenu fait l'empreinte des sources (git ls-files -co --exclude-standard).
# Relecture du lot G0 : la chaîne qui APPLIQUE les règles après la séance (bilan : admission, D(r),
# contiguïté, P, points 2, 4 et 5 ; géométrie : échelle médiane) est suivie aussi, et copiée dans la copie
# figée de la séance (preparer_seance_G.sh) : la modifier après avoir vu les données se voit.
REL_BILAN = "tools/ff1h_croise_bilan.py"
REL_GEOMETRIE = "docs/reports/data/c0_calage/geometrie"
SUIVIS = ["Cargo.toml", "Cargo.lock", "crates", "apps/cli", "apps/desktop", "lab/tools", "lab/campaigns/seanceG",
          REL_PREDICTION, "docs/reports/data/g_seance", REL_BILAN, REL_GEOMETRIE]
# DÉCISIONS laissées ouvertes par les textes qui font foi et relevées par la relecture du lot G0. Chaque
# choix change ce qui sera publié ; il s'écrit ICI (clé → choix), se committe, AVANT --figer, qui refuse
# tant qu'une valeur est None. Le registre porte la question, les options chiffrées, le choix, sa date et
# sa raison. TRANCHÉES (D1 à D5) : prises le 2026-12-06 par délégation du propriétaire, avant le gel du
# registre et avant toute capture de FF1-H (D-k3) ; appliquées dans ce script, le bilan, analyse_G.py, le plan
# (R-9) et plan_g.py.
DATE_DECISIONS = "2026-12-06"
DECISIONS = {
    "gmi_clause_a": "egaliseur",            # D1
    "definition_4_marqueurs": "produit",    # D2
    "ordre_E5p_E5": "meme_rang",            # D3
    "duree_GC_E1": "19",                    # D4
    "type_admis_E5p": "garder",             # D5
}
# Phrase imposée par D3 (écrite telle quelle dans le registre et dans le bilan, tools/ff1h_croise_bilan.py).
PHRASE_D3 = ("décision prise le 2026-12-06 après la SIMULATION au flou 0,4, où E5' refuse c8:0 et E5 l'admet ; "
             "l'ordre entre deux récepteurs de même échelle n'était écrit nulle part et deux pièces de la chaîne le "
             "tranchaient en sens contraire")
# Précision de pièces ajoutée à la phrase (sans la changer) : E5 n'a jamais été filmé en SIMULATION.
PRECISION_D3 = ("précision de pièces : E5 n'a pas été filmé dans l'essai croisé du lot A5 ; « E5 l'admet » vient du "
                "scénario de TEST de la relecture du lot G0 (résumés fabriqués sur la SIMULATION d'E5') ; E5 en "
                "SIMULATION : NOT RUN")
# Précisions d'APPLICATION de D1 (relecture adverse du lot G0-bis, 2026-12-06) : elles ne changent pas la décision,
# elles rendent la GMI de la clause (a) attribuable à la chaîne du verdict ; aucune n'admet un type de plus.
PRECISIONS_D1 = [
    ("commande : « ff1-run … --neighbor-eq --codes affiche --fast-decode <d>/dec_eq/rapport » (comparaison état par "
     "état au rapport fast-decode du VERDICT)"),
    ("recevabilité : la GMI ne juge la clause (a) que si ff1run_eq/verdict.json atteste la concordance : egaliseur = "
     "oui, exit_code 0 ou 6, agreement.states_disagree = 0, fast_decode.neighbor_eq vrai, identical = compared > 0, "
     "rapport = <d>/dec_eq/rapport ; sinon tous les types de la prise sont « non jugeable (a) » (compte 0), motif "
     "publié (ff1-run écrit types_rejeu.csv même au code 4)"),
    ("colonne : gmi_cellules_codees_bits (cellules CODÉES du code affiché, celles que lit le décodeur LDPC) ; "
     "gmi_bits compte aussi le bourrage, sur lequel l'égaliseur et l'étalonnage sont ajustés avec le vrai bit (biais "
     "positif de 8e-6 à 6,3e-5 bit en SIMULATION) ; règle la plus stricte des deux"),
    ("pertes par type des clauses (b) et (c) : types.csv du verdict (dec_eq/rapport), jamais types_rejeu.csv (dont les "
     "blocs ne comptent que les états évalués)"),
]
# Précisions d'APPLICATION de D3 (relecture adverse du lot G0-bis) : la première et la troisième appliquent le texte de
# D-k7 (« récepteurs FILMÉS ») ; la seconde (égalité de rang) n'est pas écrite dans le texte de la décision D3 :
# prudente (elle ne gonfle jamais P), elle est RETENUE le 2026-12-06, avant le gel et avant toute capture, par
# délégation du propriétaire.
PRECISIONS_D3 = [
    ("un récepteur FILMÉ dont aucune prise n'est valide (contrôle ÉCHEC ou non contrôlé, aucune reprise valide) entre "
     "au bilan comme filmé ne comptant pas, dans les deux lectures (D-k7 (ii)) ; jamais retiré comme non filmé"),
    ("à rang égal (E5' et E5), r_min est le récepteur de plus grand D(r) (lecture prudente : elle ne gonfle jamais "
     "P), l'autre récepteur étant publié à côté ; elle s'applique quand deux récepteurs du rang le plus faible qui "
     "compte comptent tous deux ; à égalité de D, le dernier dans l'ordre de l'échelle : précision d'application de "
     "D3 (ajoutée par le lot G0-bis, non écrite dans le texte de la décision D3) retenue le 2026-12-06, avant le gel "
     "et avant toute capture, par délégation du propriétaire"),
    ("D(E1) est celui du récepteur de rang 1 présent avec une prise valide ; r_min n'est jamais E1 ; sinon P est "
     "« non calculable »"),
    ("conclusion : la clause P s'écrit avec les DEUX lectures, même égales (critere_G_complements → "
     "conclusion_clause_P_D3)"),
]
DECISIONS_TRANCHEES = {
    "gmi_clause_a": {
        "nom": "D1",
        "raison": ("la clause mesure la marge du code face au canal vu par le décodeur ; juger avec une autre chaîne que "
                   "celle du verdict serait incohérent"),
        "application": ("clause (a) de D-k2 jugée avec la GMI de la chaîne qui rend le verdict (récepteur du produit AVEC "
                        "son égaliseur à voisinage, celui de « vorqalux fast-decode --neighbor-eq »), mesurée par "
                        "« ff1-labreplay ff1-run --capture … --file … --txlog … --out … --neighbor-eq » (option nouvelle ; "
                        "ff1-run traite déjà chaque type d'une capture mêlée), et non par ff1-edge ; la GMI sans égaliseur "
                        "(même commande sans --neighbor-eq) est publiée à côté, pour information ; GMI avec égaliseur "
                        "absente : type « non jugeable (a) », compte 0, jamais admis par défaut"),
        "precisions_application": PRECISIONS_D1,
    },
    "definition_4_marqueurs": {
        "nom": "D2",
        "raison": ("outil existant et figé ; lecture PLUS SÉVÈRE pour l'admission (les blocs perdus des états vus en partie "
                   "comptent)"),
        "application": ("clause (c) jugée sur les colonnes « 4 marqueurs » de types.csv telles que le produit les calcule "
                        "(blocks_4_markers, lost_4_markers du résumé de fast-decode : critère par image, sans condition sur "
                        "les cellules observées) ; l'écart au texte de D-k2 (« vus en entier ») est consigné comme décision "
                        "datée"),
    },
    "ordre_E5p_E5": {
        "nom": "D3",
        "raison": PHRASE_D3,
        "application": ("E5' (640 × 360 de près) et E5 (1280 × 720 à double distance) ont la même échelle : même rang, "
                        "chacun jugé contre la contiguïté de E1 à E4 seulement ; deux lectures de P en types admis, publiées "
                        "toutes deux : lecture RETENUE (un récepteur du rang compte s'il remplit lui-même D-k7) et lecture "
                        "STRICTE (le rang ne compte que si TOUS ses récepteurs filmés comptent) ; un récepteur d'un rang plus "
                        "faible exige toujours que tous les récepteurs filmés des rangs plus forts comptent (D-k7 inchangé) ; "
                        "à rang égal (E5' et E5), r_min est le récepteur de plus grand D(r) (lecture prudente : elle ne "
                        "gonfle jamais P), l'autre récepteur étant publié à côté (précision d'application de D3 retenue "
                        "le 2026-12-06, avant le gel et avant toute capture, par délégation du propriétaire)"),
        "precision": PRECISION_D3,
        "precisions_application": PRECISIONS_D3,
    },
    "duree_GC_E1": {
        "nom": "D4",
        "raison": ("17 s ne laissait que 6,25 % de marge au-dessus des 300 blocs de c8:0 exigés par D-k2 (c) (CALCUL "
                   "318,75) ; 19 s en laissent 18,75 % (356,25)"),
        "application": ("GC-E1 (et sa copie de seconde émission GC-E1b) à 19 s, 572 images, 4,42 Gio : révision datée du "
                        "plan (R-5 révisée par R-9) ; groupe 1 à 5,91 Gio, groupe 7 à 7,78 Gio ; place exigée priorité 1 "
                        "17,44 Gio (le texte de la décision écrivait 17,43 : somme de valeurs arrondies 16,97 + 0,46 ; "
                        "calcul exact 15,438 + 2), ≤ 2 21,37 Gio, tout 41,65 Gio ; la durée de la fonction figée (17 s, "
                        "apres_c0_registre.out § 6) n'est pas réécrite"),
    },
    "type_admis_E5p": {
        "nom": "D5",
        "raison": ("signal et capture inchangés : la prédiction de la règle est gardée et confrontée en séance ; un refus "
                   "sera publié comme prédiction démentie"),
        "application": ("le registre garde la prédiction de sa règle pour E5' (c8:0 admis, HYPOTHÈSE croisée) et note à "
                        "côté que la SIMULATION au flou 0,4 la contredit (c8:0 refusé, 60 / 1 089 blocs perdus sur 4 "
                        "marqueurs, borne 0,0679 ; admis au flou 0) ; la séance tranchera ; E5' n'est pas exigé pour "
                        "« plage large démontrée »"),
    },
}
# D4 : durées de rafale révisées (la fonction figée garde les siennes ; le gel contrôle le plan contre
# celles-ci, et la fonction à côté).
DUREES_REVISEES = {("G-C", "E1"): 19}
# D5 : note de SIMULATION à côté de la prédiction d'E5' (programme G-C).
NOTE_E5P_SIMULATION = ("SIMULATION (essai croisé republié par le lot G0, docs/reports/data/ff1_A5/GC_bilan.txt) : au flou "
                       "0,4, c8:0 REFUSÉ en E5' (60 / 1 089 blocs perdus sur 4 marqueurs, borne de Clopper-Pearson "
                       "0,0679 > 2 %) ; admis au flou 0 (0 / 1 089) : la SIMULATION contredit la prédiction au flou 0,4 ; "
                       "la séance tranchera ; un refus sera publié comme prédiction DÉMENTIE ; E5' n'est pas exigé pour "
                       "« plage large démontrée » (décision D5 du 2026-12-06)")
DECISIONS_TEXTE = {
    "gmi_clause_a": {
        "question": ("D-k2 (a) : R / GMI ≤ 0,80 avec QUELLE GMI ? La prédiction et le verdict utilisent l'égaliseur "
                     "(--neighbor-eq) ; la seule commande figée (ff1-run --codes affiche) donne la GMI du produit, sans "
                     "égaliseur (C0 § 6 : celle de l'égaliseur vient de ff1-edge)."),
        "options": {
            "egaliseur": ("GMI avec égaliseur, cohérente avec le verdict et la prédiction (c2:3 admis en E1 à 0,95 "
                          "seulement avec l'égaliseur) ; mesurée par ff1-labreplay ff1-run --neighbor-eq (option ajoutée "
                          "à ff1-run, type par type d'une capture mêlée), et non par ff1-edge"),
            "produit": ("GMI du produit (ff1-run --codes affiche, figée) ; prédictions à recalculer avec cfg = « produit » "
                        "et publiées : à 4K à la main, GMI produit 0,7842 à 0,9114 (seuil du code 3 : 0,8333), c2:3 "
                        "peut être refusé en E1 : D(E1) 760,1 → 359,8 Kio/s, P 67,0 → 31,8 (CALCUL de la relecture)"),
        }},
    "definition_4_marqueurs": {
        "question": ("D-k2 (c) : « états vus EN ENTIER sur 4 marqueurs » ; les colonnes « 4 marqueurs » de types.csv "
                     "ne posent aucune condition sur les cellules observées."),
        "options": {
            "produit": ("colonnes de types.csv telles quelles (vorqalux fast-decode figé) ; écart au texte de D-k2 consigné "
                        "comme décision datée (D-k3) ; SIMULATION : 356 des 363 états c8:0 vus en partie en 640 × 360"),
            "en_entier": ("états vus en entier (outil à écrire et éprouver avant le gel, NOT RUN) ; en E1, G-C ne montre "
                          "que 318 blocs de c8:0 en 17 s : c8:0 peut tomber sous 300 blocs, « non jugeable », D(E1) "
                          "− 11,3 Kio/s"),
        }},
    "ordre_E5p_E5": {
        "question": ("Contiguïté de D-k7 : E5' (640 × 360 de près) et E5 (1280 × 720 à double distance) ont la même "
                     "échelle (0,1583) ; dans quel ordre ?"),
        "options": {
            "registre": ("E5' avant E5 (ordre de la fonction de prédiction figée et de echelle_recepteurs ; appliqué par "
                         "tools/ff1h_croise_bilan.py) : si E5' ne compte pas, E5 ne compte pas ; SIMULATION au flou 0,4 "
                         ": P admise 7,2 (r_min E4)"),
            "meme_rang": ("E5' et E5 de même rang, chacun jugé contre E1 à E4 seulement (bilan à adapter AVANT le gel) ; "
                          "même SIMULATION : P admise 67,3 (r_min E5) si E5 admet c8:0"),
        }},
    "duree_GC_E1": {
        "question": ("GC-E1 (17 s) ne laisse que 6 % de marge au-dessus des 300 blocs de c8:0 de D-k2 (c) (CALCUL : "
                     "17 × 20 × 5/16 × 3 = 318,75 ; SIMULATION : 318)."),
        "options": {
            "17": ("garder 17 s (R-5) et écrire d'avance que c8:0 peut être « non jugeable » en E1 (19 blocs exclus "
                   "suffisent), sans effet sur le comptage d'E1 (D(E1) − 11,3 Kio/s)"),
            "19": ("19 s : 572 images, + 0,46 Gio, groupe 1 à 5,91 Gio, priorité 1 à 17,43 Gio ; R-5, plan_G.tsv et "
                   "contrôles du gel à réviser (révision datée du plan)"),
        }},
    "type_admis_E5p": {
        "question": ("E5' (640 × 360, GC-E5p) : en SIMULATION, c8:0 est REFUSÉ au flou 0,4 (60 / 1 089 blocs, borne "
                     "0,0679) et admis au flou 0 (republication du lot G0)."),
        "options": {
            "garder": ("registre inchangé ; E5' n'est pas exigé pour « plage large démontrée » (E1, E3, E4) ; un refus "
                       "est une prédiction « démentie », publiée"),
            "60_ips_E5p": ("GC-E5p filmée à 60 i/s : 0,75 Gio au lieu de 0,37, priorité ≤ 2 à 21,28 Gio (> place libre "
                           "de D:) ; écart à R-1.2 (f) (plage AE (30, 30)) et outil à changer ; NOT RUN en SIMULATION"),
            "tenue_8_GC": ("tenue 8 pour G-C : c8:0x7 (11,91 Kio/s) ou x8 (13,61) pour tenir D ≥ 10,67 ; programme "
                           "changé, SIMULATION entière à refaire ; NOT RUN"),
            "ajout_c6_0": ("ajouter c6:0 (prédit admis en E5', HYPOTHÈSE croisée, I = 0,485) ; cellule plus petite "
                           "que 8 px ; NOT RUN"),
        }},
}
BINAIRES = {  # nom : (option, variable d'environnement, chemin par défaut)
    "vorqalux.exe": ("rx", "VQ_RX", "D:/dev/VORQALUX/.target/main/release/vorqalux.exe"),
    "vorqalux-tx.exe": ("tx", "VQ_TX", "D:/dev/VORQALUX/.target/main/release/vorqalux-tx.exe"),
    "ff1-labreplay.exe": ("labreplay", "VQ_LABREPLAY", "D:/dev/VORQALUX/.target/ff1-labreplay/release/ff1-labreplay.exe"),
}
FICHIERS = [  # (nom, programme, octets, graine)
    ("gA_12m.bin", "G-A", 12 * 1024 * 1024, 0x4741),
    ("gC_512k.bin", "G-C", 512 * 1024, 0x4743),
]
PROGRAMMES_ETAPES = {"G-A": "GA", "G-C": "GC"}
# Valeurs du registre provisoire écrites dans l'ADR 0013, Rév. d (contrôle : la fonction les redonne).
ADR_REV_D = {
    "G-A": {"D": {"E1": 1295.1, "E3": 294.3, "E4": 0.0}, "P": 4.4, "S_pct": 19.1},
    "G-C": {"D": {"E1": 760.1, "E2": 359.8, "E3": 105.5, "E4": 11.3, "E5'": 11.3, "E5": 11.3, "E6": 0.0},
            "P": 67.0, "S_pct": 52.5},
}
# R-1.4 révisé par R-9 (D4, GC-E1 et GC-E1b à 19 s) ; avant : 16,97 / 20,91 / 40,72 Gio.
PLACE_R14 = {"priorite_1": 17.44, "priorite_le_2": 21.37, "tout": 41.65}   # Gio
# Rangs de l'échelle pour la contiguïté de D-k7 (D3) : récepteurs de même s_mode = même rang.
RANG_ATTENDU = {"E1": 1, "E2": 2, "E3": 3, "E4": 4, "E5'": 5, "E5": 5, "E6": 6}
PRIORITE_1 = ["GC-E4", "GC-E1", "GC-E3", "GA-E1", "GA-E3"]                # R-3 : jamais coupées
TOLERANCE_GIO = 0.005


def sortie(*a):
    print(*a, flush=True)


def sha256_octets(b):
    return hashlib.sha256(b).hexdigest()


def sha256_fichier(chemin):
    h = hashlib.sha256()
    with open(chemin, "rb") as f:
        for bloc in iter(lambda: f.read(1 << 20), b""):
            h.update(bloc)
    return h.hexdigest()


def depot(rel):
    return os.path.join(DEPOT, *rel.split("/"))


# --- Fichiers à émettre ------------------------------------------------------------------------------
def tranches(octets, graine):
    """Générateur du dépôt (tools/ff1h_croise.sh) : mêmes tranches de 1 Mio, même graine dérivée."""
    r = random.Random(0xF1C8 ^ graine)
    reste = octets
    while reste:
        k = min(reste, 1 << 20)
        yield r.randbytes(k)
        reste -= k


def empreinte_engendree(octets, graine):
    h = hashlib.sha256()
    for t in tranches(octets, graine):
        h.update(t)
    return h.hexdigest()


def engendrer(dossier, nom, octets, graine):
    """Écrit le fichier ; refuse d'écraser un fichier existant différent. Rend son SHA-256."""
    os.makedirs(dossier, exist_ok=True)
    chemin = os.path.join(dossier, nom)
    attendu = empreinte_engendree(octets, graine)
    if os.path.exists(chemin):
        if os.path.getsize(chemin) == octets and sha256_fichier(chemin) == attendu:
            return attendu
        raise RuntimeError(f"{chemin} existe et diffère du fichier engendré : non écrasé")
    tmp = chemin + ".partiel"
    with open(tmp, "wb") as f:
        for t in tranches(octets, graine):
            f.write(t)
    os.replace(tmp, chemin)
    return sha256_fichier(chemin)


# --- Fonction de prédiction figée --------------------------------------------------------------------
def charger_prediction():
    """Exécute apres_c0_registre.py (sortie capturée) ; rend (module, octets de la sortie)."""
    chemin = depot(REL_PREDICTION)
    spec = importlib.util.spec_from_file_location("apres_c0_registre_gel", chemin)
    mod = importlib.util.module_from_spec(spec)
    tampon = io.BytesIO()
    sauve = sys.stdout
    flux = io.TextIOWrapper(tampon, encoding="utf-8", newline="\n")
    sys.stdout = flux
    try:
        spec.loader.exec_module(mod)
    finally:
        sys.stdout = sauve
        flux.flush()
        octets = tampon.getvalue()
        flux.detach()
    return mod, octets


def etiquette(nature, synchronise):
    if not synchronise:
        return "CALCUL (marqueurs < 10 px : rien de synchronisé à M = 20)"
    return "CALCUL (règle unique, même cellule)" if nature == "même cellule" else "HYPOTHÈSE croisée"


def rangs(mod):
    """Rang de chaque récepteur pour la contiguïté de D-k7 (D3) : rang 1 pour la plus grande échelle,
    même rang pour deux récepteurs de même s_mode (E5' et E5)."""
    ech = sorted({round(mod.s_mode(e), 6) for e, *_ in mod.ECHELLE}, reverse=True)
    return {e: ech.index(round(mod.s_mode(e), 6)) + 1 for e, *_ in mod.ECHELLE}


def compter_par_rang(ordre, rang, propre):
    """Contiguïté de D-k7 par rang (D3). ordre : récepteurs dans l'ordre de l'échelle ; propre[e] : conditions
    (i), (iii) à (v) de e seul. Rend {lecture : {e : compte}} pour les lectures « retenue » (un récepteur du rang
    compte s'il remplit lui-même D-k7, tous les récepteurs filmés des rangs plus forts comptant) et « stricte »
    (le rang ne compte que si TOUS ses récepteurs filmés comptent)."""
    out = {"retenue": {}, "stricte": {}}
    for lecture in out:
        prefixe = True
        for r in sorted({rang[e] for e in ordre}):
            du_rang = [e for e in ordre if rang[e] == r]
            if lecture == "retenue":
                for e in du_rang:
                    out[lecture][e] = prefixe and propre[e]
                prefixe = prefixe and all(out[lecture][e] for e in du_rang)
            else:
                ok = prefixe and all(propre[e] for e in du_rang)
                for e in du_rang:
                    out[lecture][e] = ok
                prefixe = ok
    return out


def r_min_de(ordre, rang, compte, d):
    """r_min (D-k7) : récepteur qui compte du rang le plus faible ; à rang égal, D(r) le plus GRAND (P la plus
    petite : le choix ne gonfle jamais P), puis le dernier dans l'ordre de l'échelle. Rend (r_min, autres du rang)."""
    comptent = [e for e in ordre if compte[e]]
    if not comptent:
        return None, []
    r = max(rang[e] for e in comptent)
    du_rang = [e for e in comptent if rang[e] == r]
    choisi = max(reversed(du_rang), key=lambda e: d[e])
    return choisi, [e for e in du_rang if e != choisi]


def predictions(mod):
    """Prédictions à 0,95 éq. 4K par programme, récepteur et type (fonction figée, règle unique). Contiguïté
    par RANG (D3) : deux lectures de P (retenue, stricte)."""
    out = {}
    rang = rangs(mod)
    for nom, desc, spec, F, types5, echelle in mod.PROGRAMMES[:2]:
        prog = mod.analyse(spec)
        p = sum(n for _, _, n in prog)
        recs = {}
        propre, d_r = {}, {}
        for e in echelle:
            sm = mod.s_mode(e)
            synch = 6 * 20 * sm >= 10
            types = []
            for c, k, n in prog:
                x = sm * c
                i_u, nat = mod.info(c, x)
                ok = mod.admis(c, k, x)[0] and synch
                types.append({
                    "type": f"c{c}:{k}", "etats_sur_p": n, "px_mode_par_cellule": round(x, 3), "I": round(i_u, 4),
                    "R": round(mod.CODES[k][2], 4), "nature": nat, "admis_predit": ok, "etiquette": etiquette(nat, synch),
                    "net_plein_kio_s": round(mod.net(c, k), 1), "apport_kio_s": round(n / p * mod.net(c, k), 1),
                    "variantes": {
                        "prudente": mod.admis(c, k, x, regle="prudente")[0] and synch,
                        "sans_egaliseur": mod.admis(c, k, x, cfg="produit")[0] and synch,
                        "cadrage_0_93": mod.admis(c, k, mod.s_mode(e, 0.93) * c)[0] and synch,
                        "cadrage_0_97": mod.admis(c, k, mod.s_mode(e, 0.97) * c)[0] and synch,
                    }})
            lus, nats, d = mod.recepteur(prog, e, sm)
            best = max((mod.net(c, k) for c, k, _ in lus), default=0.0)
            eta = d / best if best else 0.0
            eta_m = d / mod.DSTAR[e] if mod.DSTAR[e] else 0.0
            propre[e] = d > 0 and d >= mod.D_MIN and eta >= mod.ETA_MIN - 1e-9
            d_r[e] = d
            dstar = mod.menu_best(e, sm)
            recs[e] = {
                "rang": rang[e],
                "types_admis_predits": [f"c{c}:{k}" for c, k, _ in lus],
                "nature": ("HYPOTHÈSE croisée" if "croisée" in nats else "CALCUL") if lus else
                          ("CALCUL (marqueurs < 10 px)" if not synch else "CALCUL (aucun type admis)"),
                "D_kio_s": round(d, 1), "eta_prog": round(eta, 3), "eta_menu": round(eta_m, 3),
                "D_etoile_kio_s": round(dstar[0], 1),
                "D_etoile_type": f"c{dstar[1][0]}:{dstar[1][1]}" if dstar[1] else None,
                "D_etoile_nature": ("HYPOTHÈSE croisée" if dstar[2] == "croisée" else "CALCUL") if dstar[1] else None,
                "types": types,
            }
            if nom == "G-C" and e == "E5'":
                recs[e]["note_D5"] = NOTE_E5P_SIMULATION
        comptes = compter_par_rang(echelle, rang, propre)
        for e in echelle:
            recs[e]["compte_D_k7"] = comptes["retenue"][e]
            recs[e]["compte_D_k7_stricte"] = comptes["stricte"][e]
        d1 = recs[echelle[0]]["D_kio_s"]
        d1x = mod.recepteur(prog, echelle[0], mod.s_mode(echelle[0]))[2]
        lectures = {}
        for lecture in ("retenue", "stricte"):
            rmin, autres = r_min_de([e for e in echelle if e != echelle[0]], rang, comptes[lecture], d_r)
            if rmin is not None and not comptes[lecture][echelle[0]]:
                rmin, autres = None, []
            lectures[lecture] = {"P": round(d1x / d_r[rmin], 1) if rmin else None, "r_min": rmin,
                                 "D_rmin_kio_s": round(d_r[rmin], 1) if rmin else None, "meme_rang_comptent": autres}
        out[nom] = {
            "recepteurs": recs,
            "S_pct": round(100 * (1 - d1x / mod.net(2, 3)), 1),
            "P": lectures["retenue"]["P"],
            "r_min": lectures["retenue"]["r_min"],
            "D_E1_kio_s": d1,
            "lectures_P": lectures,
            "contiguite": "par rang (décision D3 du 2026-12-06) ; P publiée en lecture retenue ET en lecture stricte",
        }
    return out


# --- Plan, R-5 -----------------------------------------------------------------------------------------
def lire_plan(chemin):
    lignes, groupes = {}, []
    with open(chemin, encoding="utf-8", newline="") as f:
        for ln in f.read().split("\n"):
            ln = ln.rstrip("\r")
            m = re.match(r"^# groupe (\d+) \((.*)\) : ([^;]*) ; ([0-9.]+) Gio", ln)
            if m:
                groupes.append({"groupe": int(m.group(1)), "quoi": m.group(2), "etapes": m.group(3).split(),
                                "gio": float(m.group(4))})
                continue
            if not ln or ln.startswith("#"):
                continue
            c = ln.split("\t")
            if c[0] == "step":
                continue
            if len(c) != 16:
                raise ValueError(f"plan : ligne à {len(c)} colonnes : {ln[:60]}")
            lignes[c[0]] = c
    return lignes, groupes


def lignes_r5():
    """Lignes de R-5, chacune remplacée par la ligne de même étape du bloc de R-9 (révision datée du
    2026-12-06, décision D4) s'il y en a une."""
    with open(depot(REL_PLAN_MD), encoding="utf-8", newline="") as f:
        texte = f.read().replace("\r\n", "\n")
    m = re.search(r"\n### R-5 [^\n]*\n(.*?)\n### ", texte, re.S)
    if not m:
        raise ValueError("ARCHITECTURES_plan.md : section R-5 introuvable")
    bloc = re.search(r"```\n(.*?)```", m.group(1), re.S)
    lignes = [ln for ln in bloc.group(1).split("\n") if ln.startswith("G")]
    m9 = re.search(r"\n### R-9 [^\n]*\n(.*?)(?:\n## |\n### |\Z)", texte, re.S)
    if not m9:
        raise ValueError("ARCHITECTURES_plan.md : section R-9 (révision datée, D4) introuvable")
    b9 = re.search(r"```\n(.*?)```", m9.group(1), re.S)
    revisees = {ln.split("\t")[0]: ln for ln in (b9.group(1).split("\n") if b9 else []) if ln.startswith("G")}
    noms = [ln.split("\t")[0] for ln in lignes]
    if not revisees or any(n not in noms for n in revisees):
        raise ValueError("ARCHITECTURES_plan.md : bloc de R-9 vide ou étape absente de R-5")
    return [revisees.get(ln.split("\t")[0], ln) for ln in lignes]


REL_ADR13 = "docs/adr/0013-comparaison-des-architectures-multiresolution.md"
# Sections des textes qui font foi depuis le 2026-12-06 (relecture du lot G0-bis) : SHA-256 de leur texte (fins de
# ligne LF), recalculé par --verifier ; changer leur prose après le gel se voit (les fichiers entiers ne sont pas
# suivis : d'autres sections peuvent évoluer).
SECTIONS_TEXTES = [
    ("ARCHITECTURES_plan.md R-9", REL_PLAN_MD, "### R-9 "),
    ("ADR 0013 Rév. j", REL_ADR13, "### Rév. j "),
]


def texte_section(rel, tete):
    """Texte d'une section (de son titre « ### … » au titre suivant de niveau ≤ 3, ou à la fin du fichier)."""
    with open(depot(rel), encoding="utf-8", newline="") as f:
        texte = f.read().replace("\r\n", "\n")
    i = texte.find("\n" + tete)
    if i < 0:
        raise ValueError(f"{rel} : section « {tete.strip()} » introuvable")
    m = re.search(r"\n#{1,3} ", texte[i + 1:])
    return texte[i + 1:i + 1 + m.start()] if m else texte[i + 1:]


def empreintes_textes():
    return {nom: {"chemin": rel, "section": tete.strip(), "sha256": sha256_octets(texte_section(rel, tete).encode("utf-8"))}
            for nom, rel, tete in SECTIONS_TEXTES}


def sonde_neighbor_eq(exe):
    """TEST : le ff1-labreplay gelé accepte-t-il `ff1-run --neighbor-eq` (D1) ? Sans --capture, il doit répondre
    « … exigés » (options obligatoires manquantes) et non « option inconnue --neighbor-eq »."""
    argv = [exe, "ff1-run", "--neighbor-eq"] if exe.lower().endswith(".exe") else ["bash", exe, "ff1-run", "--neighbor-eq"]
    try:
        p = subprocess.run(argv, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60,
                           creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    except (OSError, subprocess.SubprocessError) as e:
        return False, f"lancement impossible ({e.__class__.__name__})"
    sortie_ = (p.stdout + p.stderr).strip()
    ligne = next((ln for ln in sortie_.splitlines() if ln.strip()), "")
    return ("exigés" in sortie_ and "option inconnue" not in sortie_), ligne[:160]


def gio(taille, images):
    w, h = (int(v) for v in taille.split("x"))
    return w * h * images / 2 ** 30


def rafales(mod, plan, groupes, erreurs):
    """Prises du plan, contrôlées contre R-5, la fonction (durées) et l'échelle du registre."""
    ech = {e: (m, d) for e, m, w, d, _ in mod.ECHELLE}
    groupe_de = {s: g["groupe"] for g in groupes for s in g["etapes"]}
    out = []
    r5 = lignes_r5()
    noms_r5 = [ln.split("\t")[0] for ln in r5]
    for ln in r5:
        c = ln.split("\t")
        if c[0] not in plan or "\t".join(plan[c[0]]) != ln:
            erreurs.append(f"plan_G.tsv : ligne {c[0]} ≠ ligne R-5 du plan, révisée par R-9 (ARCHITECTURES_plan.md)")
    for etape, c in plan.items():
        if etape == "A-reglage":
            continue
        base = etape[:-1] if etape.endswith("b") and etape[:-1] in noms_r5 else etape
        if base != etape:
            ref = list(plan.get(base) or [])
            if ref:
                ref[0], ref[1] = etape, "3"
                ref[15] = ref[15].replace("séance G, ", "séance G, seconde émission (réplication), ", 1)
                if ref != c:
                    erreurs.append(f"plan_G.tsv : {etape} n'est pas la copie « seconde émission » de {base} (R-5)")
        elif etape not in noms_r5:
            erreurs.append(f"plan_G.tsv : étape {etape} absente de R-5")
        secondes = float(c[9])
        images = int(c[11])
        if images != math.ceil(secondes * 30) + 2:
            erreurs.append(f"{etape} : {images} images ≠ ⌈{secondes} × 30⌉ + 2")
        if abs(gio(c[4], images) - float(c[12])) > TOLERANCE_GIO:
            erreurs.append(f"{etape} : {c[12]} Gio ≠ {gio(c[4], images):.4f} calculés")
        if c[5] != "30" or c[6] != "-":
            erreurs.append(f"{etape} : 30 i/s sans durée d'image imposée attendus (R-1.2 (f))")
        r = {"etape": etape, "priorite": int(c[1]), "groupe": groupe_de.get(etape), "campagne": c[2], "mode": c[4],
             "secondes": secondes, "images": images, "gio": float(c[12])}
        if c[2].startswith("ff1h:"):
            kv = dict(x.split("=", 1) for x in c[2][5:].split(","))
            prog_nom = "G-A" if base.startswith("GA-") else "G-C"
            suffixe = base.split("-", 1)[1]
            e = "E5'" if suffixe == "E5p" else suffixe
            r.update({"programme": prog_nom, "recepteur": e, "distance_relative": ech[e][1]})
            spec = next(s for n, _, s, _, _, _ in mod.PROGRAMMES if n == prog_nom)
            fichier = next(f for f, pn, _, _ in FICHIERS if pn == prog_nom)
            if kv.get("program", "").replace("+", ",") != spec or kv.get("hold") != "6" or kv.get("file") != fichier:
                erreurs.append(f"{etape} : campagne {c[2]} ≠ programme {spec}, tenue 6, fichier {fichier} du registre")
            if c[4] != ech[e][0]:
                erreurs.append(f"{etape} : mode {c[4]} ≠ mode {ech[e][0]} de {e}")
            if ("double distance" in c[15]) != (ech[e][1] == 2):
                erreurs.append(f"{etape} : distance de la description ≠ distance {ech[e][1]} de {e}")
            duree = mod.DUREES.get((prog_nom, e))
            retenue = DUREES_REVISEES.get((prog_nom, e), duree)
            if retenue is None or float(retenue) != secondes:
                erreurs.append(f"{etape} : {secondes} s ≠ durée de rafale {retenue} s (fonction, § 6, D-k6"
                               + (", révisée par D4)" if (prog_nom, e) in DUREES_REVISEES else ")"))
            r["duree_fonction_s"] = duree
            if (prog_nom, e) in DUREES_REVISEES:
                r["duree_retenue_s"] = retenue
                r["revision"] = (f"décision D4 du {DATE_DECISIONS} (ARCHITECTURES_plan.md R-9) : {retenue} s au lieu des "
                                 f"{duree} s de la fonction figée")
        elif c[2].startswith("ff1:"):
            r.update({"programme": "témoin FF1 à un code", "recepteur": None})
        out.append(r)
    for g in groupes:
        tot = sum(float(plan[s][12]) for s in g["etapes"] if s in plan)
        if tot > 7.90 + 1e-9:
            erreurs.append(f"groupe {g['groupe']} : {tot:.2f} Gio > 7,90 (garde-fou de 8 Gio)")
    for s in PRIORITE_1:
        if s not in plan or plan[s][1] != "1":
            erreurs.append(f"{s} : priorité 1 attendue (R-2, R-3)")
    return out


def place_exigee(plan):
    def somme(pred):
        return sum(gio(c[4], int(c[11])) for s, c in plan.items() if s != "A-reglage" and pred(int(c[1])))
    return {"priorite_1": round(somme(lambda p: p == 1) + 2, 2), "priorite_le_2": round(somme(lambda p: p <= 2) + 2, 2),
            "tout": round(somme(lambda p: True) + 2, 2)}


# --- Émetteur hors écran : table T, types, prédiction du critère (e) ---------------------------------
def table_tx(tx, fichier, spec, travail):
    off = os.path.join(travail, "hors_ecran_" + os.path.basename(fichier))
    argv = [tx, "send", fichier, "--profile", "fast", "--program", spec, "--hold", "6", "--module", "20",
            "--offscreen", off, "--screen", "3200x2000", "--hz", "120", "--states", "1", "--initial-counter", "0"]
    p = subprocess.run(argv, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=600)
    if p.returncode != 0:
        raise RuntimeError(f"vorqalux-tx hors écran : code {p.returncode} : {p.stderr.strip()[-300:]}")
    with open(os.path.join(off, "summary.json"), encoding="utf-8") as f:
        em = json.load(f)["emission"]
    pr = em["program"]
    types = [f"c{t['cell']}:{t['code']}" for t in pr["types"]]
    dense = max(pr["types"], key=lambda t: (t["data_symbols"], -t["cell"]))
    ce = em.get("criterion_e") or {}
    return {
        "table_T": [types[s] for s in pr["slots"]],
        "types": [{"type": f"c{t['cell']}:{t['code']}", "B": t["blocks"], "m": t["m"], "S": t["data_symbols"],
                   "etats_sur_p": t["count"]} for t in pr["types"]],
        "plus_robuste": types[pr["most_robust"]],
        "exclude_densest": ",".join(x for x in types if x != f"c{dense['cell']}:{dense['code']}"),
        "fichier": {"sha256": em["file_sha256"], "octets": em["file_size"], "chunks": em["chunk_count"],
                    "fenetres": em["windows"], "etiquette": em["tag"]},
        "critere_e_compteur_0": {"fenetres": ce.get("windows"), "avertissements": ce.get("warnings"),
                                 "rapports": {r["types"]: round(r["ratio"], 3) for r in ce.get("receivers") or []}},
    }


# --- Git et empreinte des sources ---------------------------------------------------------------------
def git(*a):
    p = subprocess.run(["git", "-C", DEPOT, *a], capture_output=True, text=True, encoding="utf-8", errors="replace")
    if p.returncode != 0:
        raise RuntimeError(f"git {' '.join(a)} : {p.stderr.strip()}")
    return p.stdout


def empreinte_sources():
    noms = sorted(set(n for n in git("ls-files", "-co", "--exclude-standard", "-z", "--", *SUIVIS).split("\0")
                      if n and n != REL_REGISTRE))
    h = hashlib.sha256()
    for n in noms:
        if os.path.isfile(depot(n)):
            h.update(f"{sha256_fichier(depot(n))}  {n}\n".encode("utf-8"))
    sale = [ln[3:] for ln in git("status", "--porcelain", "--untracked-files=all", "--", *SUIVIS).splitlines()
            if ln[3:].strip('"') != REL_REGISTRE]
    return h.hexdigest(), len(noms), sale


# --- Registre -----------------------------------------------------------------------------------------
def chemin_binaire(nom, o):
    opt, var, defaut = BINAIRES[nom]
    return getattr(o, opt, None) or os.environ.get(var) or defaut


def version(exe):
    argv = [exe, "--version"] if exe.lower().endswith(".exe") else ["bash", exe, "--version"]
    try:
        p = subprocess.run(argv, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=60)
        return p.stdout.strip().splitlines()[0] if p.returncode == 0 and p.stdout.strip() else None
    except (OSError, subprocess.SubprocessError):
        return None


def construire(o, sans_binaires=False, sans_sources=False):
    """Registre complet (dictionnaire) et liste des écarts relevés en le construisant."""
    erreurs = []
    mod, sortie_pred = charger_prediction()
    with open(depot(REL_PREDICTION.replace(".py", ".out")), "rb") as f:
        out_verse = f.read()
    if sortie_pred != out_verse:
        erreurs.append("apres_c0_registre.py ne reproduit plus apres_c0_registre.out (octet pour octet)")
    pred = predictions(mod)
    for prog, ref in ADR_REV_D.items():
        for e, d in ref["D"].items():
            if pred[prog]["recepteurs"][e]["D_kio_s"] != d:
                erreurs.append(f"{prog} {e} : D = {pred[prog]['recepteurs'][e]['D_kio_s']} ≠ {d} (ADR 0013, Rév. d)")
        if pred[prog]["P"] != ref["P"] or pred[prog]["S_pct"] != ref["S_pct"]:
            erreurs.append(f"{prog} : P {pred[prog]['P']}, S {pred[prog]['S_pct']} % ≠ ADR 0013 Rév. d")
    plan, groupes = lire_plan(depot(REL_PLAN))
    prises = rafales(mod, plan, groupes, erreurs)
    place = place_exigee(plan)
    if place != PLACE_R14:
        erreurs.append(f"place exigée {place} ≠ R-1.4 révisé par R-9 (D4) {PLACE_R14}")

    fichiers = {}
    for nom, prog, octets, graine in FICHIERS:
        fichiers[nom] = {"programme": prog, "octets": octets, "chunks": math.ceil(octets / (256 * 1024)),
                         "graine": graine, "sha256": empreinte_engendree(octets, graine)}
        if getattr(o, "fichiers", None):
            ch = os.path.join(o.fichiers, nom)
            if not os.path.isfile(ch):
                erreurs.append(f"{ch} absent (--engendrer)")
            elif sha256_fichier(ch) != fichiers[nom]["sha256"]:
                erreurs.append(f"{ch} : SHA-256 ≠ fichier engendré")

    programmes = {}
    tx = chemin_binaire("vorqalux-tx.exe", o)
    travail = tempfile.mkdtemp(prefix="registre_G_")
    try:
        for nom, desc, spec, F, types5, echelle in mod.PROGRAMMES[:2]:
            prog = mod.analyse(spec)
            fnom = next(f for f, pn, _, _ in FICHIERS if pn == nom)
            t_py = [f"c{prog[t][0]}:{prog[t][1]}" for t in mod.disposition(prog)]
            types = []
            for c, k, n in prog:
                b, s = mod.blocs_symb(c, k)
                types.append({"type": f"c{c}:{k}", "etats_sur_p": n, "B": b, "m": mod.CODES[k][1], "S": s,
                              "net_plein_kio_s": round(mod.net(c, k), 1),
                              "net_d5_kio_s": round(n / sum(x[2] for x in prog) * mod.net(c, k), 1)})
            entree = {
                "description": desc, "program": spec, "p": sum(n for _, _, n in prog), "fichier": fnom,
                "types": types, "table_T": t_py,
                "table_T_source": "fonction de référence Python (apres_c0_registre.py, disposition de l'ADR 0012 § 1.2)",
                "condition_5_types": types5,
                "condition_5_equivaut": "--types exclude-densest (tous les types sauf le plus dense, plus grand S)",
                "echelle_visee": echelle,
                "predictions_0_95": pred[nom],
            }
            if not sans_binaires:
                fch = os.path.join(travail, fnom)
                engendrer(travail, fnom, fichiers[fnom]["octets"], fichiers[fnom]["graine"])
                try:
                    t = table_tx(tx, fch, spec, travail)
                except (OSError, RuntimeError, ValueError, KeyError, subprocess.SubprocessError) as e:
                    erreurs.append(f"{nom} : table T non relue dans vorqalux-tx ({e})")
                    t = None
                os.remove(fch)
                if t:
                    entree["table_T_source"] += " ; identique à vorqalux-tx send --offscreen (TEST)"
                    if t["table_T"] != t_py:
                        erreurs.append(f"{nom} : table T de vorqalux-tx {t['table_T']} ≠ fonction Python {t_py}")
                    if [(x["type"], x["B"], x["m"], x["S"], x["etats_sur_p"]) for x in t["types"]] != \
                            [(x["type"], x["B"], x["m"], x["S"], x["etats_sur_p"]) for x in types]:
                        erreurs.append(f"{nom} : B, m, S de vorqalux-tx ≠ fonction Python")
                    if t["exclude_densest"] != types5:
                        erreurs.append(f"{nom} : exclude-densest = {t['exclude_densest']} ≠ liste {types5} du registre")
                    if t["fichier"]["sha256"] != fichiers[fnom]["sha256"]:
                        erreurs.append(f"{nom} : SHA-256 lu par vorqalux-tx ≠ fichier engendré")
                    entree["vorqalux_tx_hors_ecran"] = {
                        "plus_robuste": t["plus_robuste"], "fenetres": t["fichier"]["fenetres"],
                        "chunks": t["fichier"]["chunks"], "etiquette_session_compteur_0": t["fichier"]["etiquette"],
                        "critere_e_compteur_0": t["critere_e_compteur_0"]}
            programmes[nom] = entree
    finally:
        shutil.rmtree(travail, ignore_errors=True)

    binaires = {}
    if not sans_binaires:
        for nom in BINAIRES:
            ch = chemin_binaire(nom, o)
            if not os.path.isfile(ch):
                erreurs.append(f"binaire {nom} absent : {ch}")
                continue
            binaires[nom] = {"sha256": sha256_fichier(ch), "octets": os.path.getsize(ch), "version": version(ch),
                             "chemin_gel": ch.replace("\\", "/")}
            if nom == "ff1-labreplay.exe":
                # D1 : la clause (a) exige ff1-run --neighbor-eq ; un binaire sans l'option rendrait tout « non
                # jugeable (a) » (relecture du lot G0-bis).
                ok, ligne = sonde_neighbor_eq(ch)
                binaires[nom]["ff1_run_neighbor_eq"] = {
                    "present": ok, "nature": "TEST",
                    "sonde": "ff1-run --neighbor-eq sans --capture : « … exigés » attendu, jamais « option inconnue »"}
                if not ok:
                    erreurs.append(f"ff1-labreplay gelé sans --neighbor-eq (D1) : {ch} répond « {ligne} »")

    with open(depot(REL_PLAN), "rb") as f:
        plan_sha = sha256_octets(f.read())
    with open(depot(REL_PREDICTION), "rb") as f:
        pred_sha = sha256_octets(f.read())
    git_info = {"chemins_suivis": SUIVIS}
    if not sans_sources:
        emp, n, sale = empreinte_sources()
        git_info.update({"commit_base": git("rev-parse", "HEAD").strip(), "arbre_propre": not sale,
                         "fichiers_modifies_ou_nouveaux": len(sale), "empreinte_sources": emp, "fichiers_suivis": n})
    git_info["regle"] = ("empreinte_sources = SHA-256 des lignes « <SHA-256 du contenu>  <chemin> » (ordre des chemins) "
                         "de git ls-files -co --exclude-standard sur les chemins suivis, registre_G.json exclu ; "
                         "commit attendu : commit_base, ancêtre de HEAD, sur un arbre propre (gel définitif)")

    ech = []
    rang = rangs(mod)
    if rang != RANG_ATTENDU:
        erreurs.append(f"rangs de l'échelle {rang} ≠ {RANG_ATTENDU} (décision D3 : E5' et E5 de même rang)")
    for e, mode, w, d, desc in mod.ECHELLE:
        ech.append({"recepteur": e, "etape": "E5p" if e == "E5'" else e, "rang": rang[e], "mode": mode,
                    "distance_relative": d,
                    "distance": "de près" if d == 1 else "double distance", "description": desc,
                    "s_mode_0_95": round(mod.s_mode(e), 4), "fenetre_eq4k": [round(0.93 / d, 3), round(0.97 / d, 3)],
                    "marqueurs_px_0_95": round(6 * 20 * mod.s_mode(e), 1),
                    "durees_rafale_s": {p: DUREES_REVISEES.get((p, e), mod.DUREES[(p, e)]) for p in ("G-A", "G-C")
                                        if (p, e) in mod.DUREES}})

    reg = {
        "format": FORMAT, "statut": "PROVISOIRE", "mention": MENTION_PROVISOIRE,
        "date_gel": time.strftime("%Y-%m-%dT%H:%M:%S"),
        "textes": ["docs/reports/ARCHITECTURES_plan.md, révision après C0 (R-1 à R-8)",
                   "docs/reports/ARCHITECTURES_plan.md R-9 (révision datée du 2026-12-06, décisions D1 à D5 ; fait foi "
                   "là où elle diverge de R-1 à R-8)",
                   "docs/adr/0013-comparaison-des-architectures-multiresolution.md, révision après C0 (Rév. b, d, e)",
                   "docs/adr/0013-comparaison-des-architectures-multiresolution.md Rév. j (décisions datées du "
                   "2026-12-06 ; fait foi là où elle diverge des révisions b à i)",
                   "docs/adr/0012-profil-rapide-binaire-dense-ldpc.md, révision FF1-H, précisions du lot A5",
                   "docs/reports/FF1_A5_types_meles.md § 1"],
        "textes_empreintes": empreintes_textes(),
        "nature": "CALCUL et HYPOTHÈSE croisée (prédictions) ; TEST (table T relue dans vorqalux-tx) ; aucune mesure",
        "emission": {
            "ecran": "3200x2000", "rafraichissement_hz": 120, "tenue": 6, "etats_par_s": 20.0, "module_M": 20,
            "commande": ("vorqalux-tx send <fichier> --profile fast --program <program> --hold 6 --module 20 --loop "
                         "--duration 6000 --display <écran A> --txlog <journal> --report <bilan> "
                         "(lab/tools/seanceG/emission.py start ; une émission continue par programme, jamais relancée "
                         "entre deux prises)"),
            "rebouclage_esi_min": {"G-A": 2338, "G-C": 166},
        },
        "capture": {"cadence_i_s": 30, "plage_ae": [30, 30], "luminance": "8 bits",
                    "images": "⌈s × 30⌉ + 2", "tenue_a_la_main": True,
                    "cadrage": "lab-run.sh --cadrage --step <étape> dans le mode de la prise (D-k4)"},
        "fichiers": fichiers,
        "fichiers_generateur": ("générateur du dépôt (tools/ff1h_croise.sh, étape 1) : random.Random(0xF1C8 ^ graine)"
                                ".randbytes par tranches de 1 Mio (CPython ≥ 3.9)"),
        "programmes": programmes,
        "echelle_recepteurs": ech,
        "distance_de_pres": ("non fixée en cm : la fenêtre d'échelle fait foi (cadrage) ; défaut des outils 32 cm "
                             "(lab-run.sh, preparer_seance) ; distance relevée à chaque prise (--distance-cm)"),
        "rafales": prises,
        "groupes": groupes,
        "place_exigee_gio": place,
        "decodage": {
            "verdict": "vorqalux fast-decode --capture <prise> --out <d> --expect-sha256 <SHA> --neighbor-eq",
            "publie": "vorqalux fast-decode --capture <prise> --out <d> --expect-sha256 <SHA> (sans égaliseur)",
            "condition_5": ("vorqalux fast-decode --capture <prise 1920x1080> --out <d> --expect-sha256 <SHA> "
                            "--neighbor-eq --types exclude-densest (G-A : c2:0 ; G-C : c2:2,c4:3,c8:0)"),
            "gmi_par_type": ("ff1-labreplay ff1-run --capture <prise> --file <fichier> --txlog <extrait du journal> "
                             "--out <d>/ff1run_eq --neighbor-eq --codes affiche --fast-decode <d>/dec_eq/rapport : GMI "
                             "par type AVEC égaliseur, colonne gmi_cellules_codees_bits de types_rejeu.csv, celle de la "
                             "clause (a) (décision D1) ; recevable seulement si <d>/ff1run_eq/verdict.json porte "
                             "egaliseur = oui, exit_code 0 ou 6, agreement.states_disagree = 0, fast_decode.neighbor_eq "
                             "vrai et identical = compared > 0 (rapport <d>/dec_eq/rapport) ; sinon « non jugeable (a) »"),
            "gmi_par_type_publiee": ("ff1-labreplay ff1-run --capture <prise> --file <fichier> --txlog <extrait du journal> "
                                     "--out <d>/ff1run --codes affiche : GMI du PRODUIT, sans égaliseur, publiée à côté "
                                     "pour information (D1)"),
            "net_etoile_E1": ("ff1-labreplay ff1-run --capture <prise E1> --file <fichier> --txlog <extrait du journal> "
                              "--out <d> --codes tous : NET*(E1) et S (rejeu en coset des états de 2 px ; NOT RUN sur "
                              "une capture mêlée)"),
            "echelle_mediane": ("docs/reports/data/c0_calage/geometrie/ (geometrie.py, copie figée de la séance) : échelle "
                                "médiane, étendue, vitesse du centre ; la prédiction s'applique à l'échelle médiane "
                                "MESURÉE (application à une prise FF1-H : NOT RUN)"),
            "bilan": (f"{REL_BILAN} (copie figée de la séance : gel-<commit>/bilan/) sur la disposition écrite par "
                      "analyse_G.py (première prise valide de chaque récepteur, rang de l'échelle : E5' et E5 de même "
                      "rang, D3 ; clause (a) sur ff1run_eq, D1 ; P en lecture retenue et en lecture stricte)"),
            "a_froid": "chaque prise décodée seule, par les binaires figés de ce registre",
        },
        "admission_D_k2": {
            "regle": "C3 (ADR 0013, Rév. b et c)",
            "a": ("R / GMI ≤ 0,80, GMI du type lue par le rejeu en coset ff1-run (colonne type) AVEC égaliseur "
                  "(ff1-run --neighbor-eq, décision D1 du 2026-12-06) ; GMI avec égaliseur absente : « non jugeable "
                  "(a) », compte 0, jamais admis par défaut ; GMI sans égaliseur publiée à côté"),
            "a_colonne": ("ff1run_eq/types_rejeu.csv → gmi_cellules_codees_bits (cellules codées du code affiché, "
                          "bourrage exclu ; gmi_bits, toutes cellules, publiée à côté) ; précision d'application de D1 "
                          "(relecture du lot G0-bis)"),
            "a_recevabilite": ("ff1run_eq/verdict.json : egaliseur = oui ; exit_code 0 ou 6 ; agreement.states_disagree "
                               "= 0 ; fast_decode.neighbor_eq vrai ; fast_decode.identical = fast_decode.compared > 0 ; "
                               "fast_decode.rapport = <d>/dec_eq/rapport ; sinon tous les types de la prise « non "
                               "jugeable (a) », motif publié (relecture du lot G0-bis)"),
            "b_c_source": ("pertes et colonnes « 4 marqueurs » : types.csv du verdict (dec_eq/rapport), jamais "
                           "types_rejeu.csv (blocs des seuls états évalués)"),
            "b": "NET D5 publiable sur toute la capture : ε_D5 ≤ 10 % (un état affiché jamais observé compte ses B blocs)",
            "c": ("borne haute unilatérale de Clopper-Pearson à 95 % des pertes sur les états vus en entier sur 4 "
                  "marqueurs ≤ 2 %, sur au moins 300 blocs ; sous 300 blocs : non jugeable, compte 0"),
            "c_definition_operationnelle": (
                "décision D2 du 2026-12-06 : colonnes « 4 marqueurs » de types.csv telles que le produit (vorqalux "
                "fast-decode, binaire de ce registre) les calcule (résumé : blocks_4_markers, lost_4_markers ; état "
                "décodé dont toutes les observations viennent d'images à 4 marqueurs : critère par image, SANS condition "
                "sur les cellules observées) ; écart au texte « vus en entier » consigné comme décision datée ; lecture "
                "plus sévère pour l'admission (les blocs perdus des états vus en partie comptent)"),
        },
        "planchers_D_k7": {"D_min_kio_s": round(mod.D_MIN, 2), "eta_min": mod.ETA_MIN, "F_min_chunks": 2,
                           "contiguite": ("par RANG (décision D3 du 2026-12-06) : tous les récepteurs filmés des rangs "
                                          "plus forts comptent ; E5' et E5 de même rang (5), chacun jugé contre la "
                                          "contiguïté de E1 à E4 seulement"),
                           "rangs": RANG_ATTENDU,
                           "lectures_P": {
                               "retenue": "un récepteur du rang compte s'il remplit lui-même D-k7",
                               "stricte": "le rang ne compte que si TOUS ses récepteurs filmés comptent",
                               "r_min_a_rang_egal": ("à rang égal (E5' et E5), r_min est le récepteur de plus grand "
                                                     "D(r) (lecture prudente : elle ne gonfle jamais P), l'autre "
                                                     "récepteur étant publié à côté ; précision d'application de D3 "
                                                     "(lot G0-bis, non écrite dans le texte de la décision D3) retenue "
                                                     "le 2026-12-06, avant le gel et avant toute capture, par "
                                                     "délégation du propriétaire"),
                               "filmes_sans_prise_valide": ("comptent comme filmés ne comptant pas, dans les deux "
                                                            "lectures ; jamais retirés comme non filmés"),
                               "E1": ("D(E1) du récepteur de rang 1 présent avec une prise valide, sinon P non "
                                      "calculable ; r_min jamais E1"),
                               "publication": ("les deux lectures, toujours, dans le bilan texte et JSON, et dans la "
                                               "conclusion (critere_G_complements → conclusion_clause_P_D3)"),
                               "phrase_D3": PHRASE_D3, "precision": PRECISION_D3},
                           "P": "D(E1) / D(r_min)", "S": "1 − D(E1) / NET*(E1), NET*(E1) par le rejeu en coset de la "
                                                         "prise E1 (meilleur code de 2 px admis)",
                           "publies_avec_P": "D(r_min), F, écran 3200 × 2000, η_r et η_r^menu de chaque récepteur"},
        "regle_prediction": {
            "fonction": REL_PREDICTION, "sha256": pred_sha,
            "sortie_versee_sha256": sha256_octets(out_verse), "sortie_reproduite": sortie_pred == out_verse,
            "texte": ("règle UNIQUE (docstring) : interpolation entre points de même cellule, HYPOTHÈSE croisée hors "
                      "du domaine ; code admis si R ≤ 0,80 × I ; appliquée APRÈS la séance à l'échelle MÉDIANE "
                      "MESURÉE de chaque prise ; par type « tenue » (ensemble admis = prédit), « dépassée » (un de "
                      "plus), « démentie » (un de moins) ; prédictions croisées confrontées à part ; D(r) prédit = "
                      "Σ NET D5 plein temps des types prédits × part × cadence mesurée / 20"),
        },
        "plan": {"chemin": REL_PLAN, "sha256": plan_sha,
                 "lignes_R5": "identiques au bloc R-5 du plan révisé par R-9 (ligne GC-E1, D4) (contrôlé)"},
        "critere_G": [
            {"point": 1, "texte": ("journal de l'émetteur : une session, une étiquette, un programme, aucun redémarrage "
                                   "ni commande entre la première et la dernière prise de l'émission")},
            {"point": 2, "texte": ("première prise valide (contrôle non ÉCHEC) en 3840 × 2160 et première en "
                                   "1920 × 1080 de l'émission : fichier reconstruit, SHA-256 du registre, décodage à froid")},
            {"point": 3, "texte": "définition linéaire du mode faible ≤ moitié de celle du fort (1920 face à 3840)"},
            {"point": 4, "texte": ("débit du mode faible ≤ moitié de celui du fort : débit de fichier pour G-A (deux "
                                   "durées > 5 s) ; D(r) en NET D5 pour G-C")},
            {"point": 5, "texte": ("prise 1920 × 1080 redécodée avec --types exclude-densest : fichier reconstruit "
                                   "dans la durée de la prise")},
            {"point": "G répliqué", "texte": ("seconde émission du même programme, relancée et déclarée, points 1 à 5 ; "
                                              "reprise « -bis » en nouvelle émission : l'autre mode refilmé")},
            {"point": "plage large démontrée (G-C)", "texte": ("G démontré pour G-C, et E1, E3, E4 comptent (D-k7 : "
                                                               "contiguïté, D ≥ 10,67 Kio/s, η ≥ 0,25, F ≥ 2 chunks) ; "
                                                               "E2 aussi s'il est filmé")},
        ],
        "critere_G_complements": {
            "debit_fichier_G_A": {
                "regle": ("ADR 0013 Rév. e : débit de fichier (G-A) prédit dans la fourchette [NET D5 ; brut efficace] "
                          "des types admis, à la cadence d'états mesurée"),
                "lecture_brut_efficace": ("NET D5 × 1,10 (réserve ε = 10 % non retirée ; 0,998 de manifeste gardé : "
                                          "« débit brut × 0,998 » de l'ADR 0012, L6) \u2014 LECTURE du gel, à confirmer"),  # \u2014 : texte du registre gelé, identique à l'octet
                "fourchette_kio_s_0_95": {
                    e: [v["D_kio_s"], round(v["D_kio_s"] * 1.10, 1)]
                    for e, v in pred["G-A"]["recepteurs"].items() if v["D_kio_s"] > 0},
            },
            "echecs": ["une condition du critère manque (« non démontré », condition nommée)",
                       "le mode faible ne reconstruit qu'avec le type dense",
                       "émetteur relancé ou touché dans une émission",
                       "mode, programme ou fichier différent du registre"],
            "par_prise": ("par type : blocs, pertes, ε_D5, borne de Clopper-Pearson, admission D-k2, NET D5 ; SHA-256 "
                          "ou « non reconstruit » ; échelle médiane, étendue, vitesse du centre"),
            "conclusion_imposee": (
                "« G démontré hors ligne : un appareil (Galaxy S24+), tenu à la main, deux modes de capture "
                "(3840 × 2160 et 1920 × 1080) filmés en séquence, décodage hors ligne sur PC, sur une même émission ; "
                "signal FF1-H : programme périodique de N types (cellule, code) en partage du temps, fixé avant "
                "l'émission, une seule session et une seule étiquette ; sans retour ni changement de programme », "
                "suivie de « répliqué » ou « non répliqué », puis, pour G-C, de « plage dynamique P = … (NET D5, "
                "CALCUL sur décodages mesurés) de 3840 × 2160 de près à … ; D(r_min) = … ; F = … ; écran 3200 × 2000 ; "
                "η par récepteur … ; coût au plus fort S = … » ou de « plage large non démontrée : … » ; pour G-C, "
                "deux chunks n'exercent la reconstruction par fragments qu'au minimum ; jamais « deux récepteurs », "
                "« simultanés », « temps réel » ni « validation finale »"),
            "source": "ADR 0013, Rév. e (texte qui fait foi)",
            "conclusion_clause_P_D3": {
                "regle": ("application de la décision D3 du 2026-12-06 (« aucune des deux lectures n'est cachée »), "
                          "écrite le 2026-12-06 (lot G0-bis) : dans la conclusion imposée, la clause « plage dynamique "
                          "P = … » s'écrit « P = X (lecture retenue, r_min = …, D(r_min) = …) ; P = Y (lecture stricte, "
                          "r_min = …, D(r_min) = …) », suivie de la phrase de D3, MÊME QUAND X = Y ; une lecture non "
                          "calculable s'écrit « non calculable » avec sa raison"),
                "gabarit": ("plage dynamique P = {P_retenue} (lecture retenue, r_min = {r_min_retenue}, D(r_min) = "
                            "{D_retenue} Kio/s) ; P = {P_stricte} (lecture stricte, r_min = {r_min_stricte}, D(r_min) = "
                            "{D_stricte} Kio/s) (NET D5, CALCUL sur décodages mesurés) ; " + PHRASE_D3),
                "date": DATE_DECISIONS,
            },
        },
        "decisions": [dict({"cle": k, "nom": DECISIONS_TRANCHEES[k]["nom"], "question": DECISIONS_TEXTE[k]["question"],
                            "options": DECISIONS_TEXTE[k]["options"], "choix": DECISIONS[k],
                            "date": DATE_DECISIONS if DECISIONS[k] is not None else None,
                            "raison": DECISIONS_TRANCHEES[k]["raison"] if DECISIONS[k] is not None else None,
                            "application": DECISIONS_TRANCHEES[k]["application"] if DECISIONS[k] is not None else None},
                           **{c: DECISIONS_TRANCHEES[k][c] for c in ("precision", "precisions_application")
                              if c in DECISIONS_TRANCHEES[k]})
                      for k in DECISIONS],
        "decisions_nature": ("décisions prises le 2026-12-06 par délégation du propriétaire, avant le gel du registre et "
                             "avant toute capture de FF1-H (ADR 0013 D-k3 ; ARCHITECTURES_plan.md R-9 ; ADR 0013 Rév. j)"),
        "binaires": binaires,
        "git": git_info,
    }
    for k, v in DECISIONS.items():
        if v is not None and v not in DECISIONS_TEXTE[k]["options"]:
            erreurs.append(f"décision {k} : choix « {v} » hors des options {sorted(DECISIONS_TEXTE[k]['options'])}")
    return reg, erreurs


VOLATILS = {("date_gel",), ("statut",), ("mention",), ("git", "commit_base"), ("git", "arbre_propre"),
            ("git", "fichiers_modifies_ou_nouveaux")}


def comparer(a, b, chemin=(), ecarts=None):
    ecarts = [] if ecarts is None else ecarts
    if chemin in VOLATILS or (len(chemin) == 3 and chemin[0] == "binaires" and chemin[2] == "chemin_gel"):
        return ecarts
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            if k not in a or k not in b:
                ecarts.append(f"{'/'.join(map(str, chemin + (k,)))} : {'absent du registre' if k not in a else 'absent du recalcul'}")
            else:
                comparer(a[k], b[k], chemin + (k,), ecarts)
    elif isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
        for i, (x, y) in enumerate(zip(a, b)):
            comparer(x, y, chemin + (i,), ecarts)
    elif a != b:
        ecarts.append(f"{'/'.join(map(str, chemin))} : registre {json.dumps(a, ensure_ascii=False)[:120]} ≠ "
                      f"recalcul {json.dumps(b, ensure_ascii=False)[:120]}")
    return ecarts


def ecrire_json(chemin, obj):
    tmp = chemin + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        json.dump(obj, f, ensure_ascii=False, indent=1)
        f.write("\n")
    os.replace(tmp, chemin)


def lire_registre(chemin):
    with open(chemin, encoding="utf-8") as f:
        reg = json.load(f)
    if reg.get("format") != FORMAT:
        raise ValueError(f"{chemin} : format {reg.get('format')!r} ≠ {FORMAT}")
    return reg


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    ap = argparse.ArgumentParser(description="Registre de la séance G : gel et vérification")
    ap.add_argument("--fichiers")
    ap.add_argument("--sortie", default=os.path.join(ICI, "registre_G.json"))
    ap.add_argument("--registre", default=os.path.join(ICI, "registre_G.json"))
    ap.add_argument("--figer", action="store_true")
    ap.add_argument("--verifier", action="store_true")
    ap.add_argument("--engendrer")
    ap.add_argument("--sha256-fichiers", action="store_true")
    ap.add_argument("--sans-binaires", action="store_true")
    ap.add_argument("--sans-sources", action="store_true")
    for nom, (opt, var, _) in BINAIRES.items():
        ap.add_argument("--" + opt, help=f"{nom} (défaut : ${var}, sinon chemin de build)")
    o = ap.parse_args()

    if o.sha256_fichiers:
        try:
            reg = lire_registre(o.registre)
        except (OSError, ValueError) as e:
            sortie(f"registre illisible : {e}")
            return 2
        for nom, f in reg["fichiers"].items():
            sortie(f"{f['sha256']}  {nom}")
        return 0

    if o.engendrer:
        ref = None
        if os.path.exists(o.registre):
            try:
                ref = lire_registre(o.registre)
            except (OSError, ValueError) as e:
                sortie(f"registre illisible : {e}")
                return 2
        rc = 0
        for nom, _, octets, graine in FICHIERS:
            try:
                sha = engendrer(o.engendrer, nom, octets, graine)
            except (OSError, RuntimeError) as e:
                sortie(f"ÉCART : {e}")
                rc = 1
                continue
            ok = ref is None or ref["fichiers"].get(nom, {}).get("sha256") == sha
            sortie(f"   {nom} : {octets} octets, SHA-256 {sha}"
                   + ("" if ref is None else (" = registre" if ok else " ≠ REGISTRE")))
            if not ok:
                rc = 1
        sortie(f"engendrer : {o.engendrer} ; code {rc}")
        return rc

    if o.verifier:
        try:
            reg = lire_registre(o.registre)
        except (OSError, ValueError) as e:
            sortie(f"registre illisible : {e} ; code 2")
            return 2
        try:
            calc, ecarts = construire(o, o.sans_binaires, o.sans_sources)
        except (OSError, ValueError, RuntimeError) as e:
            sortie(f"recalcul impossible : {e} ; code 2")
            return 2
        if o.sans_binaires:
            calc["binaires"] = reg.get("binaires")
            for p in calc["programmes"]:
                if "vorqalux_tx_hors_ecran" in reg["programmes"].get(p, {}):
                    calc["programmes"][p]["vorqalux_tx_hors_ecran"] = reg["programmes"][p]["vorqalux_tx_hors_ecran"]
                    calc["programmes"][p]["table_T_source"] = reg["programmes"][p]["table_T_source"]
        if o.sans_sources:
            calc["git"] = reg.get("git")
        else:
            base = reg.get("git", {}).get("commit_base")
            ok = base and subprocess.run(["git", "-C", DEPOT, "merge-base", "--is-ancestor", base, "HEAD"],
                                         capture_output=True).returncode == 0
            if not ok:
                ecarts.append(f"commit_base {base} n'est pas un ancêtre de HEAD")
            if reg.get("statut") == "FIGÉ" and not calc["git"].get("arbre_propre"):
                ecarts.append("registre FIGÉ mais arbre modifié sur les chemins suivis (git status)")
        ecarts += comparer(reg, calc)
        sortie(f"registre {o.registre} : statut {reg.get('statut')}"
               + (f" ({reg.get('mention')})" if reg.get("statut") != "FIGÉ" else "")
               + f", gelé le {reg.get('date_gel')}, commit de base {reg.get('git', {}).get('commit_base')}")
        if o.sans_binaires or o.sans_sources:
            sortie("   ATTENTION : vérification PARTIELLE (" + ", ".join(
                x for x, y in (("binaires non vérifiés", o.sans_binaires), ("sources non vérifiées", o.sans_sources)) if y)
                + ") : séance FACTICE seulement")
        for e in ecarts:
            sortie("   ÉCART : " + e)
        rc = 1 if ecarts else 0
        sortie(f"verifier : {'tout concorde' if not ecarts else str(len(ecarts)) + ' écart(s)'} ; code {rc}")
        return rc

    if not o.fichiers:
        ap.print_usage()
        return 2
    for nom, _, octets, graine in FICHIERS:
        engendrer(o.fichiers, nom, octets, graine)
    reg, erreurs = construire(o)
    if o.figer:
        ouvertes = [k for k, v in DECISIONS.items() if v is None]
        for k in ouvertes:
            erreurs.append(f"--figer : décision OUVERTE « {k} » : {DECISIONS_TEXTE[k]['question']} Options : "
                           + " | ".join(f"{c} = {t}" for c, t in DECISIONS_TEXTE[k]["options"].items())
                           + " (écrire le choix dans DECISIONS de ce script, committer, puis --figer)")
        if ouvertes:
            sortie(f"   {len(ouvertes)} décision(s) ouverte(s) : le registre reste PROVISOIRE")
        elif not reg["git"]["arbre_propre"]:
            erreurs.append(f"--figer : arbre modifié sur les chemins suivis ({reg['git']['fichiers_modifies_ou_nouveaux']} "
                           "fichier(s)) : committer d'abord")
        else:
            reg["statut"], reg["mention"] = "FIGÉ", "FIGÉ : committer ce fichier seul, sans autre changement"
    for e in erreurs:
        sortie("   ÉCART : " + e)
    if erreurs:
        sortie(f"gel : {len(erreurs)} écart(s) : registre NON écrit ; code 1")
        return 1
    ecrire_json(o.sortie, reg)
    for nom, f in reg["fichiers"].items():
        sortie(f"   {nom} : {f['octets']} octets, SHA-256 {f['sha256']}")
    for nom, b in reg["binaires"].items():
        sortie(f"   {nom} : SHA-256 {b['sha256']} ({b['version']})")
    sortie(f"gel : {o.sortie} écrit, statut {reg['statut']}, commit de base {reg['git']['commit_base']}, "
           f"arbre {'propre' if reg['git']['arbre_propre'] else 'MODIFIÉ'} ; code 0")
    return 0


if __name__ == "__main__":
    sys.exit(main())
