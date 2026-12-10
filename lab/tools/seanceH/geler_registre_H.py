#!/usr/bin/env python3
"""Registre de la séance H : contrôle du projet, gel et vérification (modèle : geler_registre_G.py de la
séance G, allégé). Bibliothèque standard seulement.

Usage (depuis n'importe où) :
  python -I -B -X utf8 lab/tools/seanceH/geler_registre_H.py --controler
      contrôle du PROJET (docs/reports/data/h_seance/registre_H_projet.json) : clés, étiquettes des
      prédictions, décisions, plan à jour (plan_h.py), empreinte du fichier émis dans la commande du
      volet A, aucun tiret cadratin dans les fichiers de la séance ; code 0 ou 1
  … --figer --seance DOSSIER [--sortie F]
      GEL : exige toutes les décisions prises (« choix » non nul) et conformes au plan (« plan_suppose »),
      un arbre PROPRE sur les chemins suivis, des binaires construits depuis le commit courant par
      preparer_seance_H.sh construire (DOSSIER/bin/revision.json, SHA256SUMS.txt) ; écrit registre_H.json
      (statut FIGÉ) et affiche son SHA-256. À committer SEUL, puis publier, AVANT la première prise.
  … --provisoire --seance DOSSIER --sortie F [--sans-sources] [--sans-binaires]
      même calcul sans les exigences du gel (statut PROVISOIRE) : essais à blanc seulement
  … --verifier [--registre F] [--seance DOSSIER] [--sans-binaires] [--sans-sources]
      relit le registre et RECALCULE tout (projet, plans, fichiers, outils de diagnostic figés, binaires
      de DOSSIER/bin, empreinte des sources, commit) ; code 0 si tout concorde, 1 sinon, 2 illisible
  … --engendrer DOSSIER     écrit gA_12m.bin et gC_512k.bin (refus si un fichier existant diffère)
  … --sha256-fichiers       lignes « <SHA-256>  <nom> » (format sha256sum : fichiers_sha256.txt)
  … --suivis                chemins suivis (arbre propre exigé), un par ligne

Fichiers : générateur du dépôt (comme la séance G) : random.Random(0xF1C8 ^ graine).randbytes par tranches
de 1 Mio ; leurs SHA-256 sont comparés à ceux du registre figé de G (mêmes fichiers). Rien ici n'est une
mesure.
"""
import argparse
import hashlib
import importlib.util
import json
import os
import random
import subprocess
import sys
import time

sys.dont_write_bytecode = True

ICI = os.path.dirname(os.path.abspath(__file__))
DEPOT = os.path.normpath(os.path.join(ICI, "..", "..", ".."))
REL_DOSSIER = "docs/reports/data/h_seance"
REL_PROJET = REL_DOSSIER + "/registre_H_projet.json"
REL_REGISTRE = REL_DOSSIER + "/registre_H.json"
REL_PLANS = [REL_DOSSIER + "/plan_H.tsv", REL_DOSSIER + "/plan_H_lab.tsv", "lab/tools/seanceH/plan_h.py"]
REL_REGISTRE_G = "docs/reports/data/g_seance/registre_G.json"
REL_MODE_EMPLOI = "docs/reports/H_seance_mode_emploi.md"
REL_PREGEL = REL_DOSSIER + "/pregel_H.json"
MECANIQUES = ("duree_mesure_A", "bloc_A")
FORMAT = "vorqalux-registre-H-1"
FICHIERS = [("gA_12m.bin", "A", 12 * 1024 * 1024, 0x4741), ("gC_512k.bin", "B", 512 * 1024, 0x4743)]
# Pièces figées des variantes de DIAGNOSTIC employées par le volet B (SHA-256 recalculés).
OUTILS_DIAG = ["docs/reports/data/g_arc_20261209/rustine3.patch", "docs/reports/data/g_arc_20261209/scripts3/c_prise.sh",
               "docs/reports/data/g_arc_20261209/scripts3/c_decode.sh", "docs/reports/data/g_rangees_20261209/rustine.patch",
               "docs/reports/data/g_rangees_20261209/scripts/r_prise.sh"]
ATTENDU_RUSTINE3 = "3adf216aea2e6d020a25638b74a84717ba4704c04fc1b3a8adcbe12f2371bdff"   # G_arc.md § 10
# Chemins dont le contenu fait l'empreinte des sources (git ls-files -co --exclude-standard).
SUIVIS = ["Cargo.toml", "Cargo.lock", "crates", "apps/cli", "apps/desktop", "apps/android", "tools/mc_rx_phone.sh",
          "tools/env.sh", "tools/build-android-libs.sh", "lab/tools", REL_DOSSIER, REL_MODE_EMPLOI,
          "docs/reports/data/g_arc_20261209", "docs/reports/data/g_rangees_20261209"]
BINAIRES = ["vorqalux.exe", "vorqalux-tx.exe", "ff1-labreplay.exe", "app-debug.apk"]
ETIQUETTES = ("MESURE antérieure", "MESURE", "DIAGNOSTIC", "CALCUL", "HYPOTHÈSE", "NOT RUN")
CLES = ["format", "statut", "mention", "date_projet", "seance", "objet", "textes", "etiquettes", "conditions_communes",
        "decisions_avant_gel", "variantes", "volet_A", "volet_B", "ne_pourra_pas_etre_conclu", "interdits", "pieces", "gel"]
TIRET = "\u2014"   # tiret cadratin, interdit dans les fichiers de la séance


def sortie(*a):
    print(*a, flush=True)


def depot(rel):
    return os.path.join(DEPOT, *rel.split("/"))


def sha256_octets(b):
    return hashlib.sha256(b).hexdigest()


def sha256_fichier(chemin):
    h = hashlib.sha256()
    with open(chemin, "rb") as f:
        for bloc in iter(lambda: f.read(1 << 20), b""):
            h.update(bloc)
    return h.hexdigest()


def tranches(octets, graine):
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


def git_argv():
    # VQ_H_GIT (essais à blanc seulement) : script bash qui remplace git (arbre propre, HEAD avancé).
    return ["bash", os.environ["VQ_H_GIT"]] if os.environ.get("VQ_H_GIT") else ["git"]


def git(*a):
    p = subprocess.run([*git_argv(), "-C", DEPOT, *a], capture_output=True, text=True, encoding="utf-8", errors="replace")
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


def lire_json(chemin):
    with open(chemin, encoding="utf-8") as f:
        return json.load(f)


def ecarts_pregel(avant, apres, chemin=()):
    """Écarts entre le projet PRÉ-GELÉ (avant la mise en route) et le projet présenté au gel. Seuls admis (relecture K5) :
    choix et decide_par des décisions mécaniques (duree_mesure_A, bloc_A), volet_A.regles.secondes et la valeur de
    --secondes de volet_A.commande_essai, que la règle de durée commande."""
    out = []
    if chemin == ("decisions_avant_gel",) and isinstance(avant, list) and isinstance(apres, list):
        if [d.get("cle") for d in avant] != [d.get("cle") for d in apres]:
            return ["decisions_avant_gel : liste des décisions changée"]
        for da, db in zip(avant, apres):
            for k in sorted(set(da) | set(db)):
                if da.get(k) != db.get(k) and not (da.get("cle") in MECANIQUES and k in ("choix", "decide_par")):
                    out.append(f"decisions_avant_gel/{da.get('cle')}/{k} changé depuis le pré-gel")
        return out
    if chemin == ("volet_A", "commande_essai") and isinstance(avant, list) and isinstance(apres, list):
        if len(avant) != len(apres) or "--secondes" not in avant:
            return ["volet_A/commande_essai changée depuis le pré-gel"]
        i = avant.index("--secondes") + 1
        return [f"volet_A/commande_essai/{j} changé depuis le pré-gel" for j, (x, y) in enumerate(zip(avant, apres))
                if x != y and j != i]
    if chemin == ("volet_A", "regles", "secondes"):
        return []
    if isinstance(avant, dict) and isinstance(apres, dict):
        for k in sorted(set(avant) | set(apres)):
            if k not in avant or k not in apres:
                out.append(f"{'/'.join(chemin + (k,))} ajouté ou retiré depuis le pré-gel")
            else:
                out += ecarts_pregel(avant[k], apres[k], chemin + (k,))
        return out
    if isinstance(avant, list) and isinstance(apres, list) and len(avant) == len(apres):
        for i, (x, y) in enumerate(zip(avant, apres)):
            out += ecarts_pregel(x, y, chemin + (str(i),))
        return out
    if avant != apres:
        out.append(f"{'/'.join(map(str, chemin))} changé depuis le pré-gel")
    return out


def budget_fils(va):
    """Pic de fils de pipeline de chaque configuration, compté comme l'application (MultiSourceLogic.kt,
    SourceMapping.peakThreads : |capteurs ∪ {0}| × (front + 1 + LDPC), la source native 0 tournant pendant la mise en
    place), contre --budget-fils de commande_essai (défaut de l'application : 16). Rend (budget, {config: pic})."""
    cmd = va.get("commande_essai", [])
    budget = int(cmd[cmd.index("--budget-fils") + 1]) if "--budget-fils" in cmd else 16
    pics = {}
    for c, d in (va.get("configurations") or {}).items():
        caps = {int(x) for x in str(d.get("capteurs", "")).split(",") if x.strip().isdigit()}
        f, l = (int(x) for x in str(d.get("fils", "2,2")).split(","))
        pics[c] = len(caps | {0}) * (f + 1 + l)
    return budget, pics


def analyse_h():
    spec = importlib.util.spec_from_file_location("analyse_h_gel", os.path.join(ICI, "analyse_H_A.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def plan_h():
    spec = importlib.util.spec_from_file_location("plan_h_gel", os.path.join(ICI, "plan_h.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


# --- Contrôle du projet ---------------------------------------------------------------------------------
A_RENSEIGNER = "À RENSEIGNER AVANT LE GEL"


def a_renseigner(o, chemin=""):
    """Chemins des valeurs qui contiennent encore « À RENSEIGNER AVANT LE GEL »."""
    if isinstance(o, dict):
        return [c for k, v in o.items() for c in a_renseigner(v, f"{chemin}/{k}")]
    if isinstance(o, list):
        return [c for i, v in enumerate(o) for c in a_renseigner(v, f"{chemin}/{i}")]
    return [chemin or "/"] if isinstance(o, str) and A_RENSEIGNER in o else []


def controler(projet, exiger_decisions=False):
    err = []
    for k in CLES:
        if k not in projet:
            err.append(f"projet : clé « {k} » absente")
    if projet.get("format") != FORMAT:
        err.append(f"projet : format {projet.get('format')!r} ≠ {FORMAT}")
    for volet in ("volet_A", "volet_B"):
        for p in projet.get(volet, {}).get("predictions", []):
            if not any(e in p.get("etiquette", "") for e in ETIQUETTES):
                err.append(f"prédiction {p.get('id')} : étiquette absente (MESURE antérieure, DIAGNOSTIC, CALCUL, HYPOTHÈSE)")
            if not p.get("enonce"):
                err.append(f"prédiction {p.get('id')} : énoncé vide")
    # Champs à renseigner avant le gel (commande et empreinte d'une variante livrée à part) : listés ; le gel les REFUSE.
    if exiger_decisions:
        for chemin in a_renseigner(projet):
            err.append(f"champ « {A_RENSEIGNER} » : {chemin} (à remplir avant le gel)")
    for k in ("QB1", "QB2", "QB2b", "QB3", "QB4"):
        if k not in projet.get("volet_B", {}).get("questions", {}) or k not in projet.get("volet_B", {}).get("criteres", {}):
            err.append(f"volet B : question ou critère {k} absent")
    for d in projet.get("decisions_avant_gel", []):
        opts = d.get("options", {})
        for k in ("recommandation", "plan_suppose"):
            if d.get(k) not in opts:
                err.append(f"décision {d.get('cle')} : {k} « {d.get(k)} » hors des options")
        if d.get("choix") is not None and d["choix"] not in opts:
            err.append(f"décision {d.get('cle')} : choix « {d['choix']} » hors des options")
        if exiger_decisions:
            if d.get("choix") is None:
                err.append(f"décision OUVERTE {d.get('cle')} : {d.get('question')} (recommandation : {d.get('recommandation')}) : "
                           "écrire « choix » dans registre_H_projet.json, committer, puis --figer")
            elif d["choix"] != d.get("plan_suppose") and not d.get("mecanique"):
                err.append(f"décision {d.get('cle')} : choix « {d['choix']} » ≠ plan (« {d.get('plan_suppose')} ») : modifier "
                           "plan_h.py, conduite_H.sh ou le projet en conséquence, régénérer (plan_h.py --write), puis "
                           "« plan_suppose » = choix")
    va = projet.get("volet_A", {})
    sha_a = empreinte_engendree(FICHIERS[0][2], FICHIERS[0][3])
    cmd = va.get("commande_essai", [])
    rg = va.get("regles", {})
    ph = plan_h()
    if "--empreinte" not in cmd or cmd[cmd.index("--empreinte") + 1] != sha_a:
        err.append("volet A : --empreinte de commande_essai ≠ SHA-256 de gA_12m.bin")
    if "--secondes" not in cmd or cmd[cmd.index("--secondes") + 1] != str(rg.get("secondes")):
        err.append("volet A : --secondes de commande_essai ≠ regles.secondes")
    if "--brut" in cmd or "--sans-empreinte" in cmd:
        err.append("volet A : --brut et --sans-empreinte interdits")
    if va.get("blocs") != ph.BLOCS:
        err.append("volet A : blocs du registre ≠ BLOCS de plan_h.py")
    if va.get("mise_en_route") != ph.MISE_EN_ROUTE:
        err.append("volet A : mise_en_route du registre ≠ MISE_EN_ROUTE de plan_h.py")
    cfgs = va.get("configurations", {})
    for b in ph.BLOCS.values():
        for c in set(b):
            if c not in cfgs or not all(cfgs[c].get(k) for k in ("capteurs", "tailles", "fils")):
                err.append(f"volet A : configuration {c} incomplète (capteurs, tailles, fils)")
    budget, pics = budget_fils(va)
    for c, pic in sorted(pics.items()):
        if pic > budget:
            err.append(f"volet A : configuration {c} : {pic} fils de pipeline au plus > --budget-fils {budget} (refusée à l'ouverture)")
    for nom, cp in (va.get("critere", {}).get("comparaisons") or {}).items():
        if cp.get("X") not in cfgs or cp.get("Y") not in cfgs:
            err.append(f"volet A : comparaison {nom} sur une configuration inconnue")
    # Choix écrits : la commande, les règles et le plan doivent les suivre (relecture M1).
    ch = {d["cle"]: d.get("choix") for d in projet.get("decisions_avant_gel", [])}
    attendus = {
        "thermique_A": lambda c: [rg.get("thermique_max"), rg.get("attente_max_s")] == [int(x) for x in c.split("/")],
        "gain_A": lambda c: c != "reduction_15" or rg.get("reduction_mediane_min") == 0.15,
        "chronometre_critere": lambda c: "CRITÈRE" in str((va.get("chronometres") or {}).get(c, {}).get("role", "")),
        "origine_chronometre_total": lambda c: (c == "lancement_essai") == ("LANCEMENT" in str(
            ((va.get("chronometres") or {}).get("a_total_utilisateur") or {}).get("definition", ""))),
        "duree_mesure_A": lambda c: int(c) == int(rg.get("secondes", -1)),
        "M32": lambda c: (c == "garder") == bool(getattr(ph, "M32", False)),
        "fils_M": lambda c: c != "4,4_uniforme" or cfgs.get("M", {}).get("fils") == "4,4",
    }
    for k, f in attendus.items():
        if ch.get(k) is not None and not f(ch[k]):
            err.append(f"décision {k} : choix « {ch[k]} » non suivi par les règles, la commande ou le plan")
    # Aucun tiret cadratin dans les fichiers de la séance (règle du projet).
    fichiers = [depot(REL_PROJET), depot(REL_MODE_EMPLOI)] + [depot(p) for p in REL_PLANS]
    fichiers += [os.path.join(ICI, n) for n in sorted(os.listdir(ICI)) if n.endswith((".py", ".sh")) and n != "plan_h.py"]
    for f in fichiers:
        if os.path.isfile(f):
            with open(f, encoding="utf-8") as fh:
                t = fh.read()
            if TIRET in t:
                err.append(f"{os.path.relpath(f, DEPOT)} : tiret cadratin")
            if "\r" in t:
                err.append(f"{os.path.relpath(f, DEPOT)} : fins de ligne CRLF (LF attendu)")
    try:
        mod = plan_h()
        texte_plan, texte_lab = mod.render()
        for rel, t in ((REL_PLANS[0], texte_plan), (REL_PLANS[1], texte_lab)):
            with open(depot(rel), encoding="utf-8", newline="") as f:
                if f.read() != t:
                    err.append(f"{rel} pas à jour (plan_h.py --write)")
    except (OSError, ValueError) as e:
        err.append(f"plan illisible : {e}")
    return err


# --- Calcul du registre ---------------------------------------------------------------------------------
def binaires_de(seance, err):
    out = {"dossier": "<séance>/bin"}
    rev_p = os.path.join(seance, "bin", "revision.json")
    if not os.path.isfile(rev_p):
        err.append(f"{rev_p} absent (preparer_seance_H.sh construire)")
        return out
    rev = lire_json(rev_p)
    out["revision"] = {k: rev.get(k) for k in ("commit", "arbre_propre", "simulation", "commandes", "cargo", "date")}
    for n in BINAIRES:
        p = os.path.join(seance, "bin", n)
        if not os.path.isfile(p):
            err.append(f"binaire {n} absent de <séance>/bin")
            continue
        out[n] = {"sha256": sha256_fichier(p), "octets": os.path.getsize(p),
                  "version": (rev.get("versions") or {}).get(n)}
        if (rev.get("sha256") or {}).get(n) != out[n]["sha256"]:
            err.append(f"{n} : SHA-256 ≠ revision.json (binaire remplacé après la construction ?)")
    g = os.path.join(seance, "bin", "G")
    if os.path.isdir(g):
        out["G"] = {n: sha256_fichier(os.path.join(g, n)) for n in sorted(os.listdir(g)) if n.endswith(".exe")}
    return out


def construire(projet, seance, sans_binaires=False, sans_sources=False, base=None):
    err = []
    reg = json.loads(json.dumps(projet))
    with open(depot(REL_PROJET), "rb") as f:
        reg["projet_sha256"] = sha256_octets(f.read())
    reg["plans"] = {}
    for rel in REL_PLANS:
        with open(depot(rel), "rb") as f:
            reg["plans"][rel] = sha256_octets(f.read())
    g = lire_json(depot(REL_REGISTRE_G))
    reg["fichiers_sha256"] = {}
    for nom, volet, octets, graine in FICHIERS:
        sha = empreinte_engendree(octets, graine)
        reg["fichiers_sha256"][nom] = {"volet": volet, "octets": octets, "graine": graine, "sha256": sha}
        if g["fichiers"].get(nom, {}).get("sha256") != sha:
            err.append(f"{nom} : SHA-256 ≠ registre figé de G")
        if seance and os.path.isfile(os.path.join(seance, nom)) and sha256_fichier(os.path.join(seance, nom)) != sha:
            err.append(f"<séance>/{nom} : SHA-256 ≠ fichier engendré")
    reg["binaires_G_reference"] = {n: g["binaires"][n]["sha256"] for n in g.get("binaires", {})}
    reg["outils_diagnostic"] = {}
    for rel in OUTILS_DIAG:
        if os.path.isfile(depot(rel)):
            reg["outils_diagnostic"][rel] = sha256_fichier(depot(rel))
        else:
            err.append(f"{rel} absent")
    # Variante de pureté 0,70 (QB2b) : pièce versée sous h_seance/purete070 ; son SHA-256 doit être celui du registre.
    p070 = depot(REL_DOSSIER + "/purete070/c_prise_purete.sh")
    attendu070 = ((projet.get("volet_B") or {}).get("decodages") or {}).get("variante_purete_070", {}).get("sha256_variante")
    if os.path.isfile(p070):
        reg["outils_diagnostic"][REL_DOSSIER + "/purete070/c_prise_purete.sh"] = sha256_fichier(p070)
        if sha256_fichier(p070) != attendu070:
            err.append("purete070/c_prise_purete.sh : SHA-256 ≠ volet_B.decodages.variante_purete_070.sha256_variante")
    else:
        reg["outils_diagnostic"][REL_DOSSIER + "/purete070/c_prise_purete.sh"] = None
    if reg["outils_diagnostic"].get(OUTILS_DIAG[0]) != ATTENDU_RUSTINE3:
        err.append("rustine3.patch : SHA-256 ≠ G_arc.md § 10")
    if not sans_binaires:
        reg["binaires"] = binaires_de(seance, err) if seance else {}
        if not seance:
            err.append("--seance DOSSIER exigé (binaires)")
    # Outils de la séance (analyse figée du volet A, admission par type, conduite, préparation) : SHA-256.
    reg["outils_seance"] = {f"lab/tools/seanceH/{n}": sha256_fichier(os.path.join(ICI, n))
                            for n in sorted(os.listdir(ICI)) if n.endswith((".py", ".sh"))}
    info = {"chemins_suivis": SUIVIS}
    if not sans_sources:
        emp, n, sale = empreinte_sources()
        info.update({"commit_base": git("rev-parse", "HEAD").strip(), "arbre_propre": not sale,
                     "fichiers_modifies_ou_nouveaux": len(sale), "empreinte_sources": emp, "fichiers_suivis": n})
        # Binaires : construits au commit C ; entre C et la base du gel (HEAD au gel, ou commit_base FIGÉ du registre
        # à la vérification), seul le projet du registre peut avoir changé sous les chemins suivis (relecture B2).
        rev = (reg.get("binaires") or {}).get("revision") or {}
        b = base or info["commit_base"]
        if not sans_binaires and rev.get("commit") and rev["commit"] != b:
            try:
                ch = [x for x in git("diff", "--name-only", rev["commit"], b, "--", *SUIVIS).split()
                      if x not in (REL_PROJET, REL_REGISTRE, REL_PREGEL)]
            except RuntimeError as e:
                ch = [f"git diff impossible ({e})"]
            if ch:
                err.append(f"binaires construits au commit {rev['commit'][:12]} ; depuis, chemins suivis changés jusqu'à "
                           f"{b[:12]} : {', '.join(ch[:5])}{' …' if len(ch) > 5 else ''} (reconstruire)")
    info["regle"] = ("empreinte_sources = SHA-256 des lignes « <SHA-256 du contenu>  <chemin> » de git ls-files -co "
                     "--exclude-standard sur les chemins suivis, registre_H.json exclu")
    reg["git"] = info
    return reg, err


VOLATILS = {("date_gel",), ("statut",), ("mention",), ("git", "commit_base"), ("git", "arbre_propre"),
            ("git", "fichiers_modifies_ou_nouveaux"), ("decisions_avant_gel",), ("projet_sha256",)}


def comparer(a, b, chemin=(), ecarts=None):
    ecarts = [] if ecarts is None else ecarts
    if chemin in VOLATILS:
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
        ecarts.append(f"{'/'.join(map(str, chemin))} : registre {json.dumps(a, ensure_ascii=False)[:100]} ≠ "
                      f"recalcul {json.dumps(b, ensure_ascii=False)[:100]}")
    return ecarts


def ecrire_json(chemin, obj):
    tmp = chemin + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        json.dump(obj, f, ensure_ascii=False, indent=1)
        f.write("\n")
    os.replace(tmp, chemin)


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    ap = argparse.ArgumentParser(description="Registre de la séance H : contrôle, gel et vérification")
    for o in ("--controler", "--figer", "--provisoire", "--verifier", "--sha256-fichiers", "--sans-binaires",
              "--sans-sources", "--suivis", "--pre-geler", "--appliquer-mise-en-route"):
        ap.add_argument(o, action="store_true")
    ap.add_argument("--seance")
    ap.add_argument("--sortie", default=depot(REL_REGISTRE))
    ap.add_argument("--registre", default=depot(REL_REGISTRE))
    ap.add_argument("--engendrer")
    ap.add_argument("--pregel", default=depot(REL_PREGEL))
    ap.add_argument("--projet-sortie", default=depot(REL_PROJET), help="--appliquer-mise-en-route : projet écrit (essais : hors dépôt)")
    o = ap.parse_args()
    try:
        projet = lire_json(depot(REL_PROJET))
    except (OSError, ValueError) as e:
        sortie(f"projet illisible : {e} ; code 2")
        return 2

    if o.suivis:
        for p in SUIVIS:
            sortie(p)
        return 0

    if o.sha256_fichiers:
        for nom, _, octets, graine in FICHIERS:
            sortie(f"{empreinte_engendree(octets, graine)}  {nom}")
        return 0

    if o.engendrer:
        rc = 0
        for nom, _, octets, graine in FICHIERS:
            try:
                sha = engendrer(o.engendrer, nom, octets, graine)
                sortie(f"   {nom} : {octets} octets, SHA-256 {sha}")
            except (OSError, RuntimeError) as e:
                sortie(f"   ÉCART : {e}")
                rc = 1
        sortie(f"engendrer : {o.engendrer} ; code {rc}")
        return rc

    if o.controler:
        err = controler(projet)
        ouvertes = [d["cle"] for d in projet.get("decisions_avant_gel", []) if d.get("choix") is None]
        libres = [d["cle"] for d in projet.get("decisions_avant_gel", []) if d.get("choix") is None and not d.get("mecanique")]
        for e in err:
            sortie("   ÉCART : " + e)
        sortie(f"   statut du projet : {projet.get('statut')} ; décisions ouvertes : {len(ouvertes)} ({', '.join(ouvertes) or 'aucune'}) ; "
               f"dont décisions LIBRES ouvertes : {len(libres)} ({', '.join(libres) or 'aucune'})")
        ar = a_renseigner(projet)
        sortie(f"   champs « {A_RENSEIGNER} » : {len(ar)} ({', '.join(ar) or 'aucun'}) : le gel les refuse")
        sortie(f"controler : {'conforme' if not err else str(len(err)) + ' écart(s)'} ; code {1 if err else 0}")
        return 1 if err else 0

    if o.verifier:
        try:
            reg = lire_json(o.registre)
        except (OSError, ValueError) as e:
            sortie(f"registre illisible : {e} ; code 2")
            return 2
        seance = o.seance
        try:
            calc, ecarts = construire(projet, seance, o.sans_binaires, o.sans_sources,
                                      base=None if o.sans_sources else reg.get("git", {}).get("commit_base"))
        except (OSError, ValueError, RuntimeError, KeyError) as e:
            sortie(f"recalcul impossible : {e} ; code 2")
            return 2
        for k in ("statut", "mention", "date_gel"):
            if k in reg:
                calc[k] = reg[k]
        calc["decisions_avant_gel"] = reg.get("decisions_avant_gel")
        if o.sans_binaires:
            calc["binaires"] = reg.get("binaires")
        if o.sans_sources:
            calc["git"] = reg.get("git")
        else:
            base = reg.get("git", {}).get("commit_base")
            ok = base and subprocess.run([*git_argv(), "-C", DEPOT, "merge-base", "--is-ancestor", base, "HEAD"],
                                         capture_output=True).returncode == 0
            if not ok:
                ecarts.append(f"commit_base {base} n'est pas un ancêtre de HEAD")
            if reg.get("statut") == "FIGÉ" and not calc["git"].get("arbre_propre"):
                ecarts.append("registre FIGÉ mais arbre modifié sur les chemins suivis")
            # Le projet ne doit pas avoir changé depuis le gel (sinon le registre ne dit plus ce qui est fait).
        # Référence au pré-gel inscrite au gel (--figer) : recalculée ici sur pregel_H.json, sinon tout registre FIGÉ
        # serait refusé (« pre_gel : absent du recalcul ») ; un pré-gel absent ou changé reste un écart.
        if "pre_gel" in reg and os.path.isfile(o.pregel):
            pg = lire_json(o.pregel)
            calc["pre_gel"] = {"sha256": sha256_fichier(o.pregel), "projet_sha256": pg.get("projet_sha256"),
                               "commit_base": pg.get("commit_base"), "date": pg.get("date")}
        if reg.get("projet_sha256") != calc.get("projet_sha256"):
            ecarts.append("registre_H_projet.json modifié depuis le gel")
        ecarts += comparer(reg, calc)
        sortie(f"registre {o.registre} : statut {reg.get('statut')}, gelé le {reg.get('date_gel')}, commit de base "
               f"{reg.get('git', {}).get('commit_base')}")
        if o.sans_binaires or o.sans_sources:
            sortie("   ATTENTION : vérification PARTIELLE (" + ", ".join(
                x for x, y in (("binaires non vérifiés", o.sans_binaires), ("sources non vérifiées", o.sans_sources)) if y)
                + ") : essai à blanc seulement")
        for e in ecarts:
            sortie("   ÉCART : " + e)
        rc = 1 if ecarts else 0
        sortie(f"verifier : {'tout concorde' if not ecarts else str(len(ecarts)) + ' écart(s)'} ; code {rc}")
        return rc

    if o.pre_geler:
        # AVANT la mise en route : fige TOUT le projet (décisions libres, chronomètres, seuils, prédictions) ; seules les
        # décisions mécaniques restent à fixer, par leur règle (relecture K5).
        if os.path.isfile(o.pregel):
            sortie(f"--pre-geler : {o.pregel} existe déjà : jamais écrasé ; code 1")
            return 1
        err = controler(projet)
        for d in projet.get("decisions_avant_gel", []):
            if d.get("mecanique") and d.get("choix") is not None:
                err.append(f"décision mécanique {d['cle']} déjà fixée : elle ne se fixe qu'après la mise en route")
            if not d.get("mecanique") and d.get("choix") is None:
                err.append(f"décision libre {d['cle']} ouverte")
        for chemin in a_renseigner(projet):
            err.append(f"champ « {A_RENSEIGNER} » : {chemin}")
        if os.path.normcase(os.path.abspath(o.pregel)) == os.path.normcase(depot(REL_PREGEL)):
            _, _, sale = empreinte_sources()
            if sale:
                err.append(f"arbre modifié sur les chemins suivis ({len(sale)} fichier(s)) : committer le projet d'abord")
        for e in err:
            sortie("   ÉCART : " + e)
        if err:
            sortie(f"pré-gel : {len(err)} écart(s) : rien n'est écrit ; code 1")
            return 1
        with open(depot(REL_PROJET), "rb") as f:
            sha_p = sha256_octets(f.read())
        ecrire_json(o.pregel, {"format": FORMAT + "-pregel", "date": time.strftime("%Y-%m-%dT%H:%M:%S"),
                               "projet_sha256": sha_p, "commit_base": None if o.sans_sources else git("rev-parse", "HEAD").strip(),
                               "admis_apres": "choix et decide_par de duree_mesure_A et bloc_A (règles écrites), volet_A.regles.secondes "
                                              "et --secondes de volet_A.commande_essai ; rien d'autre",
                               "projet": projet})
        with open(o.pregel, "rb") as f:
            sha = sha256_octets(f.read())
        sortie(f"pré-gel : {o.pregel} écrit (projet {sha_p[:16]}…), SHA-256 {sha} : committer ce fichier SEUL et publier ce "
               "SHA-256 AVANT la mise en route ; code 0")
        return 0

    if o.appliquer_mise_en_route:
        # Écrit au projet les deux décisions mécaniques telles que leurs règles les donnent (K10) ; rien d'autre.
        if not o.seance or not os.path.isfile(os.path.join(o.seance, "mise_en_route", "essais.tsv")):
            sortie("--appliquer-mise-en-route : --seance DOSSIER avec mise_en_route/essais.tsv exigé ; code 2")
            return 2
        _, choix, texte = analyse_h().regle_mise_en_route(os.path.join(o.seance, "mise_en_route"), projet)
        for d in projet["decisions_avant_gel"]:
            if d["cle"] in MECANIQUES:
                d["choix"] = choix[d["cle"]]
                d["decide_par"] = "règle écrite appliquée à la mise en route (" + time.strftime("%Y-%m-%d") + ")"
        projet["volet_A"]["regles"]["secondes"] = int(choix["duree_mesure_A"])
        cmd = projet["volet_A"]["commande_essai"]
        cmd[cmd.index("--secondes") + 1] = choix["duree_mesure_A"]
        ecrire_json(o.projet_sortie, projet)
        sortie(f"mise en route : {texte}")
        sortie(f"appliquer-mise-en-route : bloc_A = {choix['bloc_A']}, duree_mesure_A = {choix['duree_mesure_A']} (regles.secondes "
               "et --secondes alignés) écrits au projet ; committer le projet, puis --figer ; code 0")
        return 0

    if o.figer or o.provisoire:
        if o.figer and (o.sans_binaires or o.sans_sources):
            sortie("--figer : --sans-binaires et --sans-sources refusés ; code 2")
            return 2
        if o.provisoire and os.path.normcase(os.path.abspath(o.sortie)) == os.path.normcase(depot(REL_REGISTRE)):
            sortie("--provisoire : --sortie hors du dépôt exigée (registre_H.json est réservé au gel) ; code 2")
            return 2
        if o.figer and os.path.isfile(o.sortie):
            try:
                deja = lire_json(o.sortie).get("statut")
            except (OSError, ValueError):
                deja = "illisible"
            sortie(f"--figer : {o.sortie} existe déjà (statut {deja}) : jamais écrasé ; code 1")
            return 1
        err = controler(projet, exiger_decisions=o.figer)
        try:
            reg, err2 = construire(projet, o.seance, o.sans_binaires, o.sans_sources)
        except (OSError, ValueError, RuntimeError, KeyError) as e:
            sortie(f"calcul impossible : {e} ; code 2")
            return 2
        err += err2
        if o.figer:
            if not os.path.isfile(o.pregel):
                err.append("pré-gel absent (pregel_H.json) : --pre-geler AVANT la mise en route, commit, publication")
            else:
                pg = lire_json(o.pregel)
                err += ecarts_pregel(pg.get("projet"), projet)
                reg["pre_gel"] = {"sha256": sha256_fichier(o.pregel), "projet_sha256": pg.get("projet_sha256"),
                                  "commit_base": pg.get("commit_base"), "date": pg.get("date")}
            mer = os.path.join(o.seance or "", "mise_en_route")
            if not os.path.isfile(os.path.join(mer, "essais.tsv")):
                err.append("mise en route absente de la séance (<séance>/mise_en_route/essais.tsv)")
            else:
                _, choix, _ = analyse_h().regle_mise_en_route(mer, projet)
                ch = {d["cle"]: d.get("choix") for d in projet.get("decisions_avant_gel", [])}
                for k in MECANIQUES:
                    if ch.get(k) != choix[k]:
                        err.append(f"{k} = {ch.get(k)} ≠ règle écrite appliquée à la mise en route ({choix[k]})")
            if not reg["outils_diagnostic"].get(REL_DOSSIER + "/purete070/c_prise_purete.sh"):
                err.append("pièce de la variante 0,70 absente : docs/reports/data/h_seance/purete070/c_prise_purete.sh (verser le dossier)")
            if not reg["git"].get("arbre_propre"):
                err.append(f"arbre modifié sur les chemins suivis ({reg['git'].get('fichiers_modifies_ou_nouveaux')} "
                           "fichier(s)) : committer d'abord")
            rev = (reg.get("binaires") or {}).get("revision") or {}
            if rev.get("simulation") or not rev.get("arbre_propre"):
                err.append("binaires de SIMULATION ou construits sur un arbre modifié : preparer_seance_H.sh construire "
                           "sans --simulation, arbre propre")
        reg["statut"] = "FIGÉ" if o.figer else "PROVISOIRE"
        reg["mention"] = ("FIGÉ : committer ce fichier seul, publier son SHA-256, puis seulement filmer" if o.figer
                          else "PROVISOIRE : essai à blanc ou mise en route, jamais pour un essai ou une prise comptés")
        reg["date_gel"] = time.strftime("%Y-%m-%dT%H:%M:%S")
        for e in err:
            sortie("   ÉCART : " + e)
        if err:
            sortie(f"gel : {len(err)} écart(s) : registre NON écrit ; code 1")
            return 1
        ecrire_json(o.sortie, reg)
        with open(o.sortie, "rb") as f:
            sha = sha256_octets(f.read())
        sortie(f"gel : {o.sortie} écrit, statut {reg['statut']}, commit de base {reg['git'].get('commit_base')}, "
               f"SHA-256 du registre {sha} ; code 0")
        return 0

    ap.print_usage()
    return 2


if __name__ == "__main__":
    sys.exit(main())
