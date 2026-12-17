#!/usr/bin/env python3
"""Bilan de l'essai croisé FF1-H (`research/tools/ff1h_croise.sh`, ADR 0012 révision FF1-H, lot A5).

SIMULATION : caméras synthétiques non calibrées ; chaîne logicielle seulement, jamais une marge
physique ni un débit du téléphone. Lit `recepteurs.json`, le journal de l'émetteur
(`tx_txlog.jsonl`) et, pour chaque récepteur, les rapports de `vorqalux-lab fast-decode`
(`dec_eq/rapport` : verdict, `--neighbor-eq` ; `dec/rapport` : sans égaliseur ; `dec_xd/rapport` :
`--types exclude-densest`, prise E3) et, s'ils existent, `ff1run_eq/types_rejeu.csv` (GMI par type
AVEC égaliseur, cellules codées, `ff1-labreplay ff1-run --neighbor-eq --fast-decode dec_eq/rapport` :
clause (a), recevable seulement si `ff1run_eq/verdict.json` atteste que le rejeu est la chaîne du
verdict) et `ff1run/types_rejeu.csv` (GMI du produit, sans égaliseur, publiée pour information).
Les pertes par type viennent de `types.csv` du verdict ; `types_rejeu.csv` ne sert qu'à la GMI (ses
blocs ne comptent que les états évalués).

Par récepteur et par type (types.csv de fast-decode) :
* « lu » : au moins un bloc décodé et pertes ≤ 10 % (états affichés jamais observés compris) ;
* « admis SIMULATION » : règle D-k2 (C3) de l'ADR 0013 SANS sa clause (a) : (b) pertes ≤ 10 % ;
  (c) borne haute unilatérale de Clopper-Pearson à 95 % des pertes des états vus sur 4 marqueurs
  ≤ 2 %, sur au moins 300 blocs (sinon « non jugeable », compte 0) ;
* « admis D-k2 » : règle D-k2 COMPLÈTE, (a) + (b) + (c) : (a) R / GMI ≤ 0,80 avec la GMI AVEC
  égaliseur du type (décision D1 du 2026-12-06 : GMI de la chaîne qui rend le verdict) ; GMI avec
  égaliseur absente ou non recevable (contrôle de concordance de `ff1run_eq/verdict.json` en défaut) :
  « non jugeable (a) », compte 0, JAMAIS admis par défaut, motif publié ; la GMI sans
  égaliseur est publiée à côté. Clause (c) sur les colonnes « 4 marqueurs » du produit (décision D2 :
  critère par image, sans condition sur les cellules observées) ;
* NET D5 du type (cadence d'états mesurée, ε = 10 %) ; NET plein temps = NET D5 × p / k_t.
D(r) = somme des NET D5 des types comptés (variantes : lus, admis SIMULATION, admis D-k2 ; décodage
du verdict, et décodage sans égaliseur, publié) ; un récepteur compte (D-k7, ADR 0013) s'il
reconstruit le fichier (SHA-256), si D(r) ≥ 10,67 Kio/s, si η_r ≥ 0,25, si F ≥ 2 chunks et si la
CONTIGUÏTÉ tient ; P = D(E1) / D(r_min) ; coût au plus fort S = 1 − D(E1) / NET plein temps de c2:3,
« S au code affiché » : ÉCART au § 6 bis de l'ADR 0012, qui le définit sur NET*(E1) lu par le rejeu
en coset `ff1-run` des états de 2 px de la prise E1 (meilleur code admissible) ; `ff1-run --codes
affiche` ne rejoue que le code affiché et ne fournit pas NET* (consigné dans les Précisions du lot A5).
Critère de G en SIMULATION (Rév. e, points 2, 4 et 5 ; point 4 de G-C sur D(r) des types ADMIS par
D-k2, D-k7, les D des types admis sans la clause (a) et des types lus étant affichés à côté) ;
concordance de types.csv avec le journal (états par type, à un état près) ; à 0,158 : images
verrouillées, bandeaux lus, rangées propres.

Contiguïté par RANG (décision D3 du 2026-12-06) : rang de chaque récepteur dans recepteurs.json s'il
est donné (séance G : analyse_G.py, rangs du registre : E1 1, E2 2, E3 3, E4 4, E5' et E5 5, E6 6),
sinon déduit de l'échelle (échelle décroissante, même échelle = même rang) ; jamais l'ordre des
dossiers. Un récepteur exige que TOUS les récepteurs filmés des rangs plus forts comptent (D-k7).
Deux lectures de P, publiées toutes deux (texte et JSON) : lecture RETENUE (un récepteur du rang
compte s'il remplit lui-même D-k7) et lecture STRICTE (le rang ne compte que si TOUS ses récepteurs
filmés comptent) ; à rang égal (E5' et E5), r_min est le récepteur de plus grand D(r) (lecture
prudente : elle ne gonfle jamais P), l'autre récepteur étant publié à côté (précision d'application de
D3 retenue le 2026-12-06, avant le gel et avant toute capture, par délégation du propriétaire) ;
r_min n'est jamais E1 (rang 1
seul qui compte : P non calculable), et D(E1) est celui du récepteur de rang 1 présent avec une prise
valide (sinon P non calculable). Les prises « autres_prises » de recepteurs.json (séance G : prises
suivantes ou en ÉCHEC d'un récepteur) sont listées, hors bilan ; un récepteur FILMÉ dont aucune prise
n'est valide (recepteurs.json → filmes_sans_prise_valide) entre au bilan comme filmé ne comptant pas
(statut ÉCHEC, toutes variantes et lectures), nommé dans les lignes de P.

Verdict PASS : chaque récepteur prédit lecteur (recepteurs.json → predits_lecteurs s'il est donné,
séance G : registre ; sinon G-A : E1, E3 ; G-C : E1 à E5' ; autre programme : tous) reconstruit le
fichier (SHA-256 identique, décodage du verdict) ; la concordance tient pour tous ; la condition 5
tient pour E3. Code de retour 0 si PASS, 1 sinon, 2 si une entrée est illisible.
"""

import argparse
import csv
import json
import math
import os
import sys

D_MIN = 1.25 * 2 * 256 / 60.0  # 10,67 Kio/s
ETA_MIN = 0.25
F_MIN = 2 * 256 * 1024
PREDITS = {"G-A": ("E1", "E3"), "G-C": ("E1", "E2", "E3", "E4", "E5p")}
# Clause (a) de D-k2 : R / GMI ≤ 0,80. Rendements des codes décidés 0 à 3 (ADR 0012 ; CODES de
# research/reports/data/architectures_plan/apres_c0_registre.py) ; code hors table : « non jugeable (a) ».
RENDEMENTS = {0: 1 / 3, 1: 1 / 2, 2: 4 / 7, 3: 2 / 3}
SEUIL_A = 0.80
# ======================================================================================================
# POINT UNIQUE D'AJUSTEMENT (décision D1 du 2026-12-06) : sorties de `ff1-labreplay ff1-run --neighbor-eq
# --codes affiche --fast-decode <d>/dec_eq/rapport` (crates/fast/labreplay/src/ff1run.rs, en-tête). Si le nom
# d'une colonne de types_rejeu.csv ou d'un champ de verdict.json diffère, l'ajuster ICI seulement ; une colonne
# absente arrête le bilan (code 2) ; un contrôle de concordance en défaut rend la prise « non jugeable (a) » :
# jamais un type admis par défaut.
FF1RUN_EGALISEUR = "ff1run_eq"     # sous-dossier de chaque récepteur : ff1-run --neighbor-eq (clause (a))
FF1RUN_PRODUIT = "ff1run"          # sous-dossier : ff1-run sans égaliseur (publié, pour information)
FICHIER_GMI = "types_rejeu.csv"
COLONNE_TYPE = "type"
COLONNE_ETATS = "etats_evalues"
# GMI qui JUGE la clause (a) (ff1run_eq) : cellules CODÉES du code affiché seulement (perm[..blocs·n], celles
# que lit le décodeur LDPC) ; `gmi_bits` y compte aussi le bourrage, sur lequel l'égaliseur et l'étalonnage
# sont ajustés avec le vrai bit (biais positif de 1e-5 à 6e-5 bit en SIMULATION ; relecture du lot G0-bis).
COLONNE_GMI_EGALISEUR = "gmi_cellules_codees_bits"
# GMI du produit, sans égaliseur (ff1run), publiée pour information.
COLONNE_GMI = "gmi_bits"
# Marque de la chaîne AVEC égaliseur (ff1-run --neighbor-eq écrit la colonne `egaliseur` = `oui` en dernier,
# et `gmi_sans_egaliseur_bits` à côté) : exigée dans FF1RUN_EGALISEUR, sinon le bilan s'arrête (une GMI sans
# égaliseur rangée là par erreur ne doit jamais juger la clause (a)) ; refusée dans FF1RUN_PRODUIT.
COLONNE_EGALISEUR, VALEUR_EGALISEUR = "egaliseur", "oui"
# Concordance de la chaîne rejouée avec celle du verdict (verdict.json de ff1run_eq ; exigée pour que la GMI juge
# la clause (a)) : egaliseur = oui ; exit_code 0 (référence cohérente) ou 6 (partiellement incohérente, tableaux
# sans les états en cause) ; agreement.states_disagree = 0 ; fast_decode (comparaison au rapport du verdict,
# --fast-decode <d>/dec_eq/rapport) : neighbor_eq vrai, identical = compared > 0, rapport = …/dec_eq/rapport.
FICHIER_VERDICT = "verdict.json"
CODES_RECEVABLES = (0, 6)
RAPPORT_VERDICT = "dec_eq/rapport"
# ======================================================================================================
# Décision D3 (texte imposé, identique à geler_registre_G.py, PHRASE_D3 et PRECISION_D3 : test T19).
PHRASE_D3 = ("décision prise le 2026-12-06 après la SIMULATION au flou 0,4, où E5' refuse c8:0 et E5 l'admet ; "
             "l'ordre entre deux récepteurs de même échelle n'était écrit nulle part et deux pièces de la chaîne le "
             "tranchaient en sens contraire")
PRECISION_D3 = ("précision de pièces : E5 n'a pas été filmé dans l'essai croisé du lot A5 ; « E5 l'admet » vient du "
                "scénario de TEST de la relecture du lot G0 (résumés fabriqués sur la SIMULATION d'E5') ; E5 en "
                "SIMULATION : NOT RUN")
LECTURES = {
    "retenue": "un récepteur du rang compte s'il remplit lui-même D-k7 (tous les rangs plus forts comptant)",
    "stricte": "le rang ne compte que si TOUS ses récepteurs filmés comptent",
}


def cp_haute(k, n, conf=0.95):
    """Borne haute unilatérale de Clopper-Pearson (k pertes sur n blocs)."""
    if n <= 0:
        return float("nan")
    if k >= n:
        return 1.0

    def cdf(p):
        # P(X ≤ k) pour X ~ B(n, p), en log.
        if p <= 0.0:
            return 1.0
        if p >= 1.0:
            return 0.0
        lp, lq = math.log(p), math.log1p(-p)
        lc = 0.0  # log C(n, 0)
        tot = 0.0
        m = None
        termes = []
        for i in range(k + 1):
            if i > 0:
                lc += math.log(n - i + 1) - math.log(i)
            termes.append(lc + i * lp + (n - i) * lq)
        m = max(termes)
        tot = sum(math.exp(t - m) for t in termes)
        return math.exp(m) * tot

    lo, hi = 0.0, 1.0
    for _ in range(80):
        mid = (lo + hi) / 2
        if cdf(mid) > 1 - conf:
            lo = mid
        else:
            hi = mid
    return hi


def lire_json(chemin):
    with open(chemin, encoding="utf-8") as f:
        return json.load(f)


def resume(d, sous):
    p = os.path.join(d, sous, "rapport", "summary.json")
    return lire_json(p) if os.path.exists(p) else None


def lire_gmi(d, sous, egaliseur=False):
    """GMI par type de `<d>/<sous>/types_rejeu.csv` : {type : (GMI, états évalués)}, None si le fichier
    manque ; egaliseur : colonne COLONNE_GMI_EGALISEUR (clause (a)), sinon COLONNE_GMI. Une colonne attendue
    absente, (egaliseur) une ligne sans la marque `egaliseur` = `oui`, ou (sans égaliseur) une ligne qui la
    porte, lève ValueError (bilan arrêté, code 2)."""
    p = os.path.join(d, sous, FICHIER_GMI)
    if not os.path.exists(p):
        return None
    with open(p, encoding="utf-8", newline="") as fh:
        lignes = list(csv.DictReader(fh))
        champs = set(lignes[0].keys()) if lignes else set()
    colonne = COLONNE_GMI_EGALISEUR if egaliseur else COLONNE_GMI
    # Marque d'abord : un ff1-run lancé sans --neighbor-eq n'a ni la marque ni la colonne des cellules codées.
    if egaliseur and any(x.get(COLONNE_EGALISEUR) != VALEUR_EGALISEUR for x in lignes):
        raise ValueError(f"{p} : colonne {COLONNE_EGALISEUR} absente ou ligne sans {COLONNE_EGALISEUR} = {VALEUR_EGALISEUR} : "
                         "ff1-run lancé SANS --neighbor-eq ? (la clause (a) exige la GMI avec égaliseur, décision D1 ; "
                         "si seul le nom de la marque a changé, ajuster le POINT UNIQUE D'AJUSTEMENT)")
    manque = [c for c in (COLONNE_TYPE, colonne, COLONNE_ETATS) if lignes and c not in champs]
    if manque:
        raise ValueError(f"{p} : colonne(s) {', '.join(manque)} absente(s) (colonnes : {', '.join(sorted(champs))}) ; "
                         "ajuster le POINT UNIQUE D'AJUSTEMENT de research/tools/ff1h_croise_bilan.py")
    if not egaliseur and any(x.get(COLONNE_EGALISEUR) == VALEUR_EGALISEUR for x in lignes):
        raise ValueError(f"{p} : ligne avec {COLONNE_EGALISEUR} = {VALEUR_EGALISEUR} : ff1-run lancé AVEC --neighbor-eq "
                         f"dans {sous}/, dont la GMI est publiée « sans égaliseur »")
    out = {}
    for x in lignes:
        try:
            out[x[COLONNE_TYPE]] = (float(x[colonne]), int(float(x[COLONNE_ETATS] or 0)))
        except (TypeError, ValueError):
            out[x[COLONNE_TYPE]] = (None, 0)
    return out


def controle_egaliseur(d):
    """Concordance de ff1run_eq avec la chaîne du verdict (décision D1 ; relecture du lot G0-bis) : rend
    (recevable, motif). Non recevable : la GMI ne juge pas la clause (a) (tous les types de la prise « non
    jugeable (a) », motif publié) ; jamais une admission."""
    p = os.path.join(d, FF1RUN_EGALISEUR, FICHIER_VERDICT)
    try:
        v = lire_json(p)
    except (OSError, ValueError) as e:
        return False, f"{FF1RUN_EGALISEUR}/{FICHIER_VERDICT} absent ou illisible ({e.__class__.__name__})"
    motifs = []
    if v.get(COLONNE_EGALISEUR) != VALEUR_EGALISEUR:
        motifs.append(f"{COLONNE_EGALISEUR} = {v.get(COLONNE_EGALISEUR)!r} (exigé : {VALEUR_EGALISEUR!r})")
    if v.get("exit_code") not in CODES_RECEVABLES:
        motifs.append(f"exit_code {v.get('exit_code')} (recevables : {', '.join(map(str, CODES_RECEVABLES))})")
    dis = (v.get("agreement") or {}).get("states_disagree")
    if dis != 0:
        motifs.append(f"agreement.states_disagree {dis} (exigé : 0 ; sinon le rejeu n'est pas la chaîne du produit)")
    fd = v.get("fast_decode") or {}
    if fd.get("neighbor_eq") is not True:
        motifs.append(f"fast_decode.neighbor_eq {fd.get('neighbor_eq')!r} (comparaison au rapport du verdict, "
                      f"--fast-decode <d>/{RAPPORT_VERDICT}, absente ou sans --neighbor-eq)")
    cmp_, same = fd.get("compared"), fd.get("identical")
    if not (isinstance(cmp_, int) and cmp_ > 0 and same == cmp_):
        motifs.append(f"fast_decode : {same} états identiques sur {cmp_} comparés (exigé : tous, au moins un)")
    rap = str(fd.get("rapport") or "").replace(chr(92), "/").rstrip("/")
    if not rap.endswith(RAPPORT_VERDICT):
        motifs.append(f"fast_decode.rapport {rap or 'absent'} (exigé : <d>/{RAPPORT_VERDICT})")
    return (not motifs), " ; ".join(motifs)


def rangees_propres(d, sous):
    p = os.path.join(d, sous, "rapport", "images.csv")
    if not os.path.exists(p):
        return None
    v = []
    with open(p, encoding="utf-8", newline="") as f:
        for r in csv.DictReader(f):
            if r.get("verrouillee") == "1":
                try:
                    v.append(float(r["rangees_propres"]))
                except (KeyError, ValueError):
                    pass
    return sum(v) / len(v) if v else None


def journal_types(chemin):
    """Compteur → type (`c<cellule>:<code>`) des lignes state du journal."""
    out = {}
    with open(chemin, encoding="utf-8") as f:
        for ligne in f:
            ligne = ligne.strip()
            if not ligne:
                continue
            v = json.loads(ligne)
            if v.get("type") == "state" and "cell" in v:
                out[v["counter"]] = f"c{v['cell']}:{v['code']}"
    return out


def etats_journal(jt, premier, dernier):
    n = {}
    span = (dernier - premier) % (1 << 32)
    for c, t in jt.items():
        if (c - premier) % (1 << 32) <= span:
            n[t] = n.get(t, 0) + 1
    return n


def clause_a(t, gmi_eq):
    """Clause (a) de D-k2 avec la GMI AVEC égaliseur (D1) : (statut, R, R / GMI)."""
    r = RENDEMENTS.get(t.get("code"))
    g = (gmi_eq or {}).get(t["type"])
    if r is None:
        return "non jugeable (a)", None, None
    if g is None or g[0] is None or g[1] <= 0 or g[0] <= 0:
        return "non jugeable (a)", r, None
    q = r / g[0]
    return ("oui" if q <= SEUIL_A else "non"), r, q


def bilan_types(s, gmi_eq=None, gmi_produit=None):
    """Types d'un résumé fast-decode : lus, admis SIMULATION (sans la clause (a)), admis D-k2 (complète),
    NET."""
    out = []
    for t in s.get("types") or []:
        if not t.get("known", True):
            continue
        pertes = t.get("loss_pct")
        net = t.get("net_d5_kio_s") or 0.0
        k, p = t.get("residues") or 0, t.get("period") or 0
        plein = net * p / k if k else 0.0
        b4, l4 = t.get("blocks_4_markers", 0), t.get("lost_4_markers", 0)
        # Sans bloc vu sur 4 marqueurs : borne absente (null dans bilan.json ; NaN n'est pas du
        # JSON valide).
        cp = cp_haute(l4, b4) if b4 else None
        lu = t.get("blocks_decoded", 0) > 0 and pertes is not None and pertes <= 10.0
        if not lu:
            adm = "non"
        elif b4 < 300:
            adm = "non jugeable"
        else:
            adm = "oui" if cp <= 0.02 else "non"
        a, r, q = clause_a({"type": t["type"], "code": t.get("code")}, gmi_eq)
        # D-k2 complète : un refus (b, c ou a) l'emporte ; sinon « non jugeable » (c, puis a) ; jamais
        # « oui » sans GMI avec égaliseur.
        if adm == "non" or a == "non":
            dk2 = "non"
        elif adm == "non jugeable":
            dk2 = "non jugeable" if a == "oui" else "non jugeable (a, c)"
        elif a != "oui":
            dk2 = "non jugeable (a)"
        else:
            dk2 = "oui"
        gp = (gmi_produit or {}).get(t["type"])
        out.append({
            "type": t["type"], "cellule": t["cell_px"], "code": t["code"],
            "etats_affiches": t.get("states_shown"), "blocs_affiches": t.get("blocks_shown"),
            "blocs_decodes": t.get("blocks_decoded"), "pertes_pct": pertes,
            "net_d5_kio_s": net, "net_plein_kio_s": plein, "debit_livre_kio_s": t.get("delivered_kio_s"),
            "blocs_4_marqueurs": b4, "perdus_4_marqueurs": l4, "cp95_haute": cp,
            "lu": lu, "admis_simulation": adm,
            "R": r, "gmi_egaliseur": (gmi_eq or {}).get(t["type"], (None, 0))[0],
            "gmi_produit": gp[0] if gp else None,
            "R_sur_gmi_egaliseur": q, "clause_a": a, "admis_D_k2": dk2,
        })
    return out


def d_de(types, cle):
    if cle == "lu":
        lus = [t for t in types if t["lu"]]
    elif cle == "dk2":
        lus = [t for t in types if t["admis_D_k2"] == "oui"]
    else:
        lus = [t for t in types if t["admis_simulation"] == "oui"]
    d = sum(t["net_d5_kio_s"] for t in lus)
    m = max((t["net_plein_kio_s"] for t in lus), default=0.0)
    return d, (d / m if m else 0.0), [t["type"] for t in lus]


def f(v, n=1):
    return "-" if v is None or (isinstance(v, float) and math.isnan(v)) else f"{v:.{n}f}"


def rangs_de(rr):
    """Rang de contiguïté : celui de recepteurs.json s'il est donné pour tous, sinon déduit de l'échelle
    (décroissante ; même échelle = même rang)."""
    if all(r.get("rang") is not None for r in rr):
        return {id(r): r["rang"] for r in rr}
    ech = sorted({round(float(r["echelle"]), 6) for r in rr}, reverse=True)
    return {id(r): ech.index(round(float(r["echelle"]), 6)) + 1 for r in rr}


def compter_par_rang(rr, rang, propre):
    """D-k7 par rang (D3) : {lecture : {id(r) : compte}} ; rr dans l'ordre de l'échelle."""
    out = {"retenue": {}, "stricte": {}}
    for lecture in out:
        prefixe = True
        for k in sorted({rang[id(r)] for r in rr}):
            du_rang = [r for r in rr if rang[id(r)] == k]
            if lecture == "retenue":
                for r in du_rang:
                    out[lecture][id(r)] = prefixe and propre[id(r)]
                prefixe = prefixe and all(out[lecture][id(r)] for r in du_rang)
            else:
                ok = prefixe and all(propre[id(r)] for r in du_rang)
                for r in du_rang:
                    out[lecture][id(r)] = ok
                prefixe = ok
    return out


def r_min_de(rr, rang, compte, d):
    """Récepteur qui compte du rang le plus faible, rang 1 (E1) EXCLU (comme r_min_de du registre : seul E1 qui
    compte, P non calculable) ; à rang égal, plus grand D(r) (puis le dernier dans l'ordre ; précision
    d'application de D3 écrite au registre, retenue le 2026-12-06, avant le gel et avant toute capture, par
    délégation du propriétaire). Rend (r_min, autres récepteurs du même rang qui comptent)."""
    comptent = [r for r in rr if compte[id(r)] and rang[id(r)] > 1]
    if not comptent:
        return None, []
    k = max(rang[id(r)] for r in comptent)
    du_rang = [r for r in comptent if rang[id(r)] == k]
    choisi = max(reversed(du_rang), key=lambda r: d[id(r)])
    return choisi, [r for r in du_rang if r is not choisi]


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--work", required=True)
    a = ap.parse_args()
    sys.stdout.reconfigure(newline="\n")
    w = a.work
    try:
        cfg = lire_json(os.path.join(w, "recepteurs.json"))
        jt = journal_types(os.path.join(w, "tx_txlog.jsonl"))
    except (OSError, ValueError) as e:
        print(f"entrée illisible : {e}", file=sys.stderr)
        return 2
    prog = cfg["programme"]
    predits = cfg.get("predits_lecteurs") or PREDITS.get(prog)
    taille = cfg["taille"]
    print(f"--- bilan de l'essai croisé FF1-H, programme {prog} ({cfg['texte']}) ; "
          f"SIMULATION : caméras synthétiques non calibrées, aucune mesure ---")
    print(f"fichier {taille} octets, SHA-256 {cfg['sha256']} ; écran {cfg['ecran']}, M = "
          f"{cfg['module']}, tenue {cfg['tenue']} ; {cfg['etats_emis']} états émis")
    recs = []
    for r in cfg["recepteurs"]:
        d = os.path.join(w, r["dossier"])
        s = resume(d, "dec_eq")
        if s is None:
            print(f"{r['nom']} : rapport du verdict absent", file=sys.stderr)
            return 2
        s0 = resume(d, "dec")
        sx = resume(d, "dec_xd")
        try:
            gmi_eq = lire_gmi(d, FF1RUN_EGALISEUR, egaliseur=True)
            gmi = lire_gmi(d, FF1RUN_PRODUIT)
        except (OSError, ValueError) as e:
            print(f"entrée illisible : {e}", file=sys.stderr)
            return 2
        # D1 : la GMI avec égaliseur ne juge la clause (a) que si la chaîne rejouée EST celle du verdict.
        if gmi_eq is None:
            eq_recevable, eq_motif = False, f"GMI avec égaliseur absente ({FF1RUN_EGALISEUR}/{FICHIER_GMI})"
        else:
            eq_recevable, eq_motif = controle_egaliseur(d)
            if not eq_recevable:
                eq_motif = f"GMI avec égaliseur NON RECEVABLE ({FF1RUN_EGALISEUR}/{FICHIER_VERDICT} : {eq_motif})"
        types = bilan_types(s, gmi_eq if eq_recevable else None, gmi)
        lu = d_de(types, "lu")
        adm = d_de(types, "adm")
        dk2 = d_de(types, "dk2")
        types0 = None if s0 is None else bilan_types(s0)
        conc = None
        if s.get("banner_counters"):
            c0, c1 = s["banner_counters"]
            ej = etats_journal(jt, c0, c1)
            conc = all(abs((t["etats_affiches"] or 0) - ej.get(t["type"], 0)) <= 1 for t in types) \
                and all(ej.get(k, 0) <= 1 or any(t["type"] == k for t in types) for k in ej)
        recs.append({
            "nom": r["nom"], "rang": r.get("rang"), "capteur": r["capteur"], "echelle": r["echelle"], "flou": r["flou"],
            "secondes": r["secondes"], "statut": s["status"], "sha_ok": bool(s.get("sha_match")),
            "debit_fichier_kio_s": s.get("useful_kio_s"),
            "secondes_jusqu_au_fichier": s.get("seconds_useful_to_complete"),
            "etats_par_s": s.get("states_per_s"), "images": s.get("frames"),
            "images_verrouillees": s.get("frames_locked"), "images_bandeau": s.get("frames_banner"),
            "rangees_propres": rangees_propres(d, "dec_eq"), "epoques": s.get("epochs"),
            "conflits_type": s.get("type_conflicts"), "types": types,
            "D_lu": lu[0], "eta_lu": lu[1], "types_lus": lu[2],
            "D_admis": adm[0], "eta_admis": adm[1], "types_admis": adm[2],
            "D_admis_D_k2": dk2[0], "eta_admis_D_k2": dk2[1], "types_admis_D_k2": dk2[2],
            "sans_egaliseur": None if s0 is None else {
                "statut": s0["status"], "sha_ok": bool(s0.get("sha_match")),
                "D_lu": d_de(types0, "lu")[0], "eta_lu": d_de(types0, "lu")[1],
                "types_lus": d_de(types0, "lu")[2],
                "D_admis": d_de(types0, "adm")[0],
                "eta_admis": d_de(types0, "adm")[1],
                "types_admis": d_de(types0, "adm")[2],
                "debit_fichier_kio_s": s0.get("useful_kio_s"),
                "secondes_jusqu_au_fichier": s0.get("seconds_useful_to_complete")},
            "exclude_densest": None if sx is None else {
                "statut": sx["status"], "secondes_jusqu_au_fichier": sx.get("seconds_useful_to_complete"),
                "debit_fichier_kio_s": sx.get("useful_kio_s")},
            "concordance_journal": conc, "gmi_ff1run": None if gmi is None else {k: v[0] for k, v in gmi.items()},
            "gmi_ff1run_egaliseur": None if gmi_eq is None else {k: v[0] for k, v in gmi_eq.items()},
            "gmi_egaliseur_recevable": eq_recevable, "gmi_egaliseur_motif": None if eq_recevable else eq_motif,
        })
    # Récepteurs FILMÉS sans aucune prise valide (séance G : analyse_G.py, contrôle ÉCHEC ou non contrôlée,
    # aucune reprise valide ; relecture du lot G0-bis) : présents dans le bilan, ne comptant dans AUCUNE
    # variante ni lecture (D-k7 (ii) : « tous les récepteurs FILMÉS plus forts comptent »).
    presents = {r["nom"] for r in recs}
    for x in cfg.get("filmes_sans_prise_valide") or []:
        if x["nom"] in presents:
            continue
        recs.append({
            "nom": x["nom"], "rang": x.get("rang"), "capteur": x.get("capteur") or "-",
            "echelle": float(x.get("echelle") or 0.0), "flou": x.get("flou", 0), "secondes": x.get("secondes"),
            "statut": "ÉCHEC", "sha_ok": False, "sans_prise_valide": True, "etape": x.get("etape"),
            "raison": x.get("raison"), "debit_fichier_kio_s": None, "secondes_jusqu_au_fichier": None,
            "etats_par_s": None, "images": None, "images_verrouillees": None, "images_bandeau": None,
            "rangees_propres": None, "epoques": None, "conflits_type": None, "types": [],
            "D_lu": 0.0, "eta_lu": 0.0, "types_lus": [], "D_admis": 0.0, "eta_admis": 0.0, "types_admis": [],
            "D_admis_D_k2": 0.0, "eta_admis_D_k2": 0.0, "types_admis_D_k2": [], "sans_egaliseur": None,
            "exclude_densest": None, "concordance_journal": None, "gmi_ff1run": None, "gmi_ff1run_egaliseur": None,
            "gmi_egaliseur_recevable": False, "gmi_egaliseur_motif": "aucune prise valide",
        })
    ok = True
    motifs = []
    bilan_plages = {}
    for flou in sorted({r["flou"] for r in recs}):
        rr = [r for r in recs if r["flou"] == flou]
        rang = rangs_de(rr)
        rr.sort(key=lambda r: rang[id(r)])     # tri stable : ordre de recepteurs.json à rang égal
        for r in rr:
            r["rang_contiguite"] = rang[id(r)]
        print(f"\n== flou {flou} px ==")
        print("récepteur  capteur     échelle  statut      fichier Kio/s  en s   types lus (pertes ≤ 10 %)"
              "      D lus  η     D admis SIM  (sans égaliseur : statut, D lus, D admis SIM)  [D admis D-k2]")
        for r in rr:
            se = r["sans_egaliseur"]
            print(f"{r['nom']:<10} {r['capteur']:<11} {r['echelle']:<7.4g}  {r['statut']:<11} "
                  f"{f(r['debit_fichier_kio_s']):>12}  {f(r['secondes_jusqu_au_fichier']):>5}  "
                  f"{','.join(r['types_lus']) or 'aucun':<30} {f(r['D_lu']):>7}  {f(r['eta_lu'], 2):<5} "
                  f"{f(r['D_admis']):>7}"
                  + (f"      ({se['statut']}, {f(se['D_lu'])}, {f(se['D_admis'])})" if se else "")
                  + f"  [{f(r['D_admis_D_k2'])}]")
            for t in r["types"]:
                print(f"    {t['type']:<6} blocs {t['blocs_decodes']}/{t['blocs_affiches']} "
                      f"pertes {f(t['pertes_pct'], 2)} % ; NET D5 {f(t['net_d5_kio_s'])} Kio/s "
                      f"(plein temps {f(t['net_plein_kio_s'])}) ; 4 marqueurs {t['perdus_4_marqueurs']}"
                      f"/{t['blocs_4_marqueurs']} perdus, CP95 {f(t['cp95_haute'], 4)} ; admis SIM "
                      f"{t['admis_simulation']} ; (a) "
                      + (f"R / GMI égaliseur {f(t['R_sur_gmi_egaliseur'], 3)}" if t["R_sur_gmi_egaliseur"] is not None
                         else ("GMI avec égaliseur absente" if r["gmi_ff1run_egaliseur"] is None
                               else "GMI avec égaliseur non recevable"))
                      + f" ; admis D-k2 {t['admis_D_k2']}")
            if r.get("sans_prise_valide"):
                print(f"    filmé, AUCUNE prise valide ({r['etape']} : {r['raison']}) : ne compte dans aucune variante")
            if r["gmi_ff1run_egaliseur"]:
                print("    GMI par type AVEC égaliseur, cellules codées (ff1-run --neighbor-eq, clause (a), prise "
                      + r["nom"] + ") : " + ", ".join(f"{k} {f(v, 4)}" for k, v in r["gmi_ff1run_egaliseur"].items())
                      + ("" if r["gmi_egaliseur_recevable"] else " (NON RECEVABLE : ne juge pas la clause (a))"))
            if r["gmi_ff1run_egaliseur"] is not None and not r["gmi_egaliseur_recevable"]:
                print(f"    clause (a) non jugeable pour toute la prise : {r['gmi_egaliseur_motif']}")
            if r["gmi_ff1run"]:
                print("    GMI par type sans égaliseur (ff1-run, rejeu en coset, publiée, prise " + r["nom"] + ") : "
                      + ", ".join(f"{k} {f(v, 4)}" for k, v in r["gmi_ff1run"].items()))
            if r["echelle"] < 0.2:
                n = r["images"] or 0
                print(f"    à {r['echelle']} : images verrouillées {r['images_verrouillees']}/{n}, "
                      f"avec bandeau {r['images_bandeau']}/{n}, rangées propres (moyenne des images "
                      f"verrouillées) {f(r['rangees_propres'], 3)}")
            if r["concordance_journal"] is False:
                ok = False
                motifs.append(f"{r['nom']} (flou {flou}) : types.csv ne concorde pas avec le journal")
        # Plage dynamique (D-k7), cinq variantes : décodage du verdict en types lus, admis sans la
        # clause (a), admis D-k2 complète ; décodage sans égaliseur en types lus et admis sans (a).
        # Chacune en lecture retenue ET en lecture stricte (D3).
        variantes = (
            ("types lus", lambda r: (r["statut"], r["sha_ok"], r["D_lu"], r["eta_lu"])),
            ("types admis SIMULATION",
             lambda r: (r["statut"], r["sha_ok"], r["D_admis"], r["eta_admis"])),
            ("types admis D-k2, clause (a) avec égaliseur",
             lambda r: (r["statut"], r["sha_ok"], r["D_admis_D_k2"], r["eta_admis_D_k2"])),
            ("sans égaliseur, types lus",
             lambda r: (lambda x: (x["statut"], x["sha_ok"], x["D_lu"], x["eta_lu"]) if x
                        else ("NOT RUN", False, 0.0, 0.0))(r["sans_egaliseur"])),
            ("sans égaliseur, types admis SIMULATION",
             lambda r: (lambda x: (x["statut"], x["sha_ok"], x["D_admis"], x["eta_admis"]) if x
                        else ("NOT RUN", False, 0.0, 0.0))(r["sans_egaliseur"])),
        )
        plages = bilan_plages.setdefault(str(flou), {})
        for nomv, val in variantes:
            propre = {id(r): (val(r)[0] == "PASS" and val(r)[1] and val(r)[2] >= D_MIN
                              and val(r)[3] >= ETA_MIN and taille >= F_MIN) for r in rr}
            dval = {id(r): val(r)[2] for r in rr}
            comptes = compter_par_rang(rr, rang, propre)
            for r in rr:
                r.setdefault("comptes_D_k7", {})[nomv] = {x: comptes[x][id(r)] for x in comptes}
            # D(E1) : celui du récepteur de RANG 1, présent avec une prise valide ; jamais un récepteur plus
            # faible à sa place (relecture du lot G0-bis).
            e1 = rr[0]
            e1_valide = rang[id(e1)] == 1 and not e1.get("sans_prise_valide")
            d1 = val(e1)[2] if e1_valide else 0.0
            plein = next((t["net_plein_kio_s"] for t in e1["types"] if t["type"] == "c2:3"), None) if e1_valide else None
            s_cout = 1 - d1 / plein if plein else None
            sans_prise = [x for x in rr if x.get("sans_prise_valide")]
            note_sp = "".join(f" ; filmé sans prise valide, ne compte pas : {x['nom']} ({x['etape']}, {x['raison']})"
                              for x in sans_prise)
            entree = {}
            for lecture in ("retenue", "stricte"):
                rmin, autres = r_min_de(rr, rang, comptes[lecture], dval)
                tete = f"plage dynamique SIMULATION ({nomv}), lecture {lecture}"
                if rmin is not None and e1_valide and d1 > 0:
                    dmin = dval[id(rmin)]
                    p = d1 / dmin
                    entree[lecture] = {"P": p, "D_E1": d1, "r_min": rmin["nom"], "D_rmin": dmin, "S": s_cout,
                                       "meme_rang_comptent": [{"nom": x["nom"], "D": dval[id(x)]} for x in autres]}
                    print(f"{tete} : P = D({e1['nom']}) / D({rmin['nom']}) = {f(d1)} / {f(dmin)} = {f(p, 1)}"
                          + "".join(f" ; même rang, compte aussi : {x['nom']} (D {f(dval[id(x)])})" for x in autres)
                          + f" ; coût au plus fort S (au code affiché c2:3, pas NET*) = "
                          f"{f(100 * s_cout if s_cout is not None else None)} %" + note_sp)
                else:
                    raison = ("le récepteur de rang 1 (E1) est absent du bilan ou sans prise valide" if not e1_valide
                              else "aucun récepteur ne compte" if not any(comptes[lecture].values())
                              else "aucun récepteur de rang > 1 ne compte")
                    entree[lecture] = {"P": None, "D_E1": d1 if e1_valide else None, "r_min": None, "D_rmin": None,
                                       "S": s_cout, "meme_rang_comptent": [], "raison": raison}
                    print(f"{tete} : non calculable ({raison}"
                          + ("" if taille >= F_MIN else " ; F < 2 chunks") + ")" + note_sp)
                entree[lecture]["sans_prise_valide"] = [x["nom"] for x in sans_prise]
            # Clés de la lecture retenue au premier niveau (lecteurs des bilans antérieurs), stricte à part.
            plages[nomv] = dict(entree["retenue"], lecture="retenue", stricte=entree["stricte"])
        # Critère de G en SIMULATION.
        par = {}
        for r in rr:
            par.setdefault(r["nom"], r)
        e1, e3 = par.get("E1"), par.get("E3")
        if e1 and e3:
            p2 = all(x["statut"] == "PASS" for x in (e1, e3))
            if prog == "G-A":
                a_, b_ = e3["debit_fichier_kio_s"], e1["debit_fichier_kio_s"]
                p4 = a_ is not None and b_ is not None and a_ <= 0.5 * b_
                t4 = f"débit de fichier E3 {f(a_)} ≤ ½ E1 {f(b_)}"
            else:
                # D(r) de D-k7 : types ADMIS par D-k2 COMPLÈTE (clause (a) avec égaliseur, D1) ; admis
                # sans la clause (a) et types lus affichés en information.
                p4 = e1["D_admis_D_k2"] > 0 and e3["D_admis_D_k2"] <= 0.5 * e1["D_admis_D_k2"]
                t4 = (f"D admis D-k2 (E3) {f(e3['D_admis_D_k2'])} ≤ ½ D admis D-k2 (E1) {f(e1['D_admis_D_k2'])} ; "
                      f"sans la clause (a) : {f(e3['D_admis'])} et {f(e1['D_admis'])} ; types lus : "
                      f"{f(e3['D_lu'])} et {f(e1['D_lu'])}")
            sp = [x["nom"] for x in (e1, e3) if x.get("sans_prise_valide")]
            if sp:
                p4 = False
                t4 += f" ; non jugeable : {', '.join(sp)} sans prise valide"
            xd = e3["exclude_densest"]
            p5 = bool(xd) and xd["statut"] == "PASS"
            print(f"critère de G (SIMULATION, Rév. e) : point 2 (E1 et E3 reconstruisent) "
                  f"{'oui' if p2 else 'NON'} ; point 4 ({t4}) {'oui' if p4 else 'NON'} ; point 5 "
                  f"(E3 --types exclude-densest : {xd['statut'] if xd else 'NOT RUN'}"
                  f"{', fichier en ' + f(xd['secondes_jusqu_au_fichier']) + ' s' if xd else ''}) "
                  f"{'oui' if p5 else 'NON'}")
            if not p5:
                ok = False
                motifs.append(f"condition 5 (E3, flou {flou})")
        for r in rr:
            if (predits is None or r["nom"] in predits) and not (r["statut"] == "PASS" and r["sha_ok"]):
                ok = False
                motifs.append(f"{r['nom']} (flou {flou}) prédit lecteur, statut {r['statut']}")
    # Récepteurs prédits lecteurs mais absents du bilan (non filmés, ou sans prise valide) : le verdict
    # PASS ne vaut que pour les récepteurs présents (relecture du lot G0).
    absents = [x for x in (predits or ()) if x not in {r["nom"] for r in recs}]
    if absents:
        print("récepteurs prédits lecteurs ABSENTS du bilan (non filmés ou sans prise valide) : " + ", ".join(absents)
              + " ; le verdict ne porte que sur les récepteurs présents")
    autres = cfg.get("autres_prises") or []
    for x in autres:
        print(f"hors bilan (publiée à part) : {x.get('etape')} ({x.get('nom')}) : {x.get('raison')}")
    rangs_txt = ", ".join(f"{r['nom']} {r['rang_contiguite']}" for r in sorted(
        {r["nom"]: r for r in recs}.values(), key=lambda r: r["rang_contiguite"]))
    lectures = {"contiguite": ("par rang (décision D3 du 2026-12-06) : " + ("rangs de recepteurs.json"
                               if all(r.get("rang") is not None for r in recs) else "rangs déduits de l'échelle")
                               + f" ({rangs_txt})"),
                "retenue": LECTURES["retenue"], "stricte": LECTURES["stricte"],
                "r_min_a_rang_egal": "D(r) le plus grand (P la plus petite) ; l'autre récepteur est écrit à côté",
                "decision": PHRASE_D3, "precision": PRECISION_D3}
    print(f"\nlectures de P : contiguïté {lectures['contiguite']} ; lecture retenue : {LECTURES['retenue']} ; "
          f"lecture stricte : {LECTURES['stricte']} ; {PHRASE_D3} ({PRECISION_D3}).")
    print("clause (a) de D-k2 : R / GMI ≤ 0,80 avec la GMI AVEC égaliseur (ff1-run --neighbor-eq, "
          f"{FF1RUN_EGALISEUR}/{FICHIER_GMI}, colonne {COLONNE_GMI_EGALISEUR}, décision D1), recevable seulement si "
          f"{FF1RUN_EGALISEUR}/{FICHIER_VERDICT} atteste la chaîne du verdict (exit_code 0 ou 6, 0 état en désaccord, "
          f"fast-decode {RAPPORT_VERDICT} identique) ; absente ou non recevable : « non jugeable (a) », compte 0 ; GMI "
          f"sans égaliseur ({FF1RUN_PRODUIT}/{FICHIER_GMI}) publiée à côté. Clause (c) : colonnes « 4 marqueurs » du "
          "produit (décision D2). Pertes par type : types.csv du verdict, jamais types_rejeu.csv.")
    with open(os.path.join(w, "bilan.json"), "w", encoding="utf-8", newline="\n") as fh:
        json.dump({"programme": prog, "recepteurs": recs, "plages": bilan_plages, "lectures_P": lectures,
                   "pass": ok, "motifs": motifs, "predits_absents": absents, "autres_prises": autres}, fh,
                  ensure_ascii=False, indent=1)
    print("\nVERDICT (SIMULATION) :", ("PASS" + (" (INCOMPLET : " + ", ".join(absents) + " absents)" if absents else ""))
          if ok else "FAIL" + " - " + " ; ".join(motifs))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
