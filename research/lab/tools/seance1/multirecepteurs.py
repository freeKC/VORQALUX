#!/usr/bin/env python3
"""Question (d), multirésolution : applique la règle d'équité de MODULATIONS.md §6.1 (écrite avant
tout résultat, amendements 1 à 5 compris) - P1 Haar contre multiplexage spatial de cellules
binaires (`binary_mix`).

Usage :
    python -I -X utf8 research/lab/tools/seance1/multirecepteurs.py <dossier de séance> [--etapes m|d|m,d]
        [--ecran A|B] [--out DIR]
    python -I -X utf8 research/lab/tools/seance1/multirecepteurs.py --point '÷1=<analyse>' \\
        [--point '÷1=<analyse d'une autre répétition>'] --point '÷2=<analyse>' … \\
        [--inverse '÷1=<analyse>' …] [--resolutions '÷1,÷2'] [--probe probe.json]
        [--nature SIMULATION] [--out DIR]

Ensemble R des résolutions exigées (amendement 5) : ÷1, ÷1,5, ÷2, ÷3, ÷4, moins les tailles que
`probe.json` (caméra arrière principale ; `<séance>/probe.json`, ou `--probe`) n'annonce pas.
Sans point direct valide à UNE résolution de R, toutes les paires sortent « incomplet ».
`--resolutions` (mode `--point` seulement) déclare un R réduit : lecture manuelle, signalée comme
telle dans le rapport, jamais un verdict de séance.

Séance : deux familles d'étapes. « m » (défaut quand elle existe) = campagne dédiée
multirecepteurs_ecran{A,B}.json, ÷1 = A-m1 (3840×2160), ÷1,5 = A-m5 (2560×1440), ÷2 = A-m3
(1920×1080), ÷3 = A-m6 (1280×720), ÷4 = A-m7 (960×540), ordre inverse A-m2 (÷1) et A-m4 (÷2) ;
« d » = campagne générale modulations_ecran*.json (A-d1, A-d5, A-d3, A-d6, A-d7 ; inverse A-d2,
A-d4). `--etapes m,d` cumule les deux familles (mêmes émissions, mêmes paramètres). Chaque étape
peut avoir été RÉPÉTÉE (`lab-run.sh --rep N`, dossiers <étape>, <étape>-r2, … ; run.json →
repetition) : les répétitions d'une même résolution sont CUMULÉES, chaque état de chaque
répétition formant une grappe (amendement 3) ; une capture en ÉCHEC (check.json) est ignorée,
TOUTE autre capture compte (amendement 5 : une répétition refaite avec `--suffix bis` alors que
la première n'était pas en ÉCHEC s'ajoute, elle ne la remplace pas) ; un même dossier n'est lu
qu'une fois ; une émission absente d'une des répétitions n'a pas de point à cette résolution. Une
résolution sans capture directe est remplacée par le rejeu réduit de la 1re répétition
(<étape>/multires/multires.csv : ÷1,5 de ÷1, ÷1,5 de ÷2 pour ÷3, ÷2 de ÷2 pour ÷4) ; AUCUN rejeu
n'est validé sur `utile_final` (MODULATIONS.md §5 et §8.3) : colonnes publiées, exclues du
verdict. `--point R=DIR` désigne directement un dossier d'analyse (conditions.csv, report.json) ;
répété pour une même résolution, il cumule des répétitions ; `--inverse R=DIR` de même pour
l'ordre inverse. Les évaluations de codes (`vqlab codes`) sont lues dans le dossier frère
`codes/` de chaque dossier d'analyse (`<étape>/codes/codes_states.csv`).

Verdict « RS dur » (amendements 3 et 5) : pour chaque émission codée E et résolution r, u_E(r) =
utile_final cumulé (Kio/s) et intervalle CONSERVATEUR PAR ÉTATS : Wilson sur m_eff = (Σn)²/Σn²
grappes (états), fraction Σk/Σn, × débit à fraction 1. E est significativement meilleure que F
en r si bas_E(r) > haut_F(r) ; E domine F si toutes deux ont un point à CHAQUE résolution de R,
si E est significativement meilleure en au moins une résolution où les deux ne sont pas
saturées (fractions ≥ 0,99 toutes deux : l'écart ne vient que du débit brut, règle 6),
significativement pire en aucune, et derrière F EN VALEUR en aucune (amendement 5 : sinon
« domination non établie », puissance insuffisante à cette résolution) ; frontière prudente =
non dominées parmi les émissions complètes. Verdict d'une paire : « suspendu » si une émission
de la paire dérive d'un ordre à l'autre (intervalles direct et inverse disjoints) ;
« incomplet » si une émission de la paire manque à une résolution de R ou si une résolution de R
n'a pas de point direct valide ; « P1 sert mieux… » ; « le multiplexage suffit » (dominée par un
témoin `binary_mix`) ; « dominée par un binaire simple » ; sinon « non tranché », qualifié de
« compromis établi » ou de « puissance insuffisante ». L'intervalle par grappes de Kish de
l'amendement 1 (NON CONSERVATEUR) est publié pour information, jamais utilisé.

Verdict « codes souples » (amendement 4) : même critère, avec pour u_E(r) la somme sur les
classes de E (étages Haar, tailles de cellule du témoin ; la condition entière pour un binaire
simple) du débit utile de `vqlab codes` au meilleur (code, entrelacement ∈ {aucun, etat}) PAR
CLASSE, choisi sur une moitié des états (parité de l'état, toutes répétitions de la résolution) et
évalué sur l'autre, et réciproquement (validation croisée à deux plis : chaque état est évalué
avec un code choisi sans lui) ; intervalle conservateur par états sur la fraction des octets
utiles possibles. Il complète, sans le remplacer, le verdict RS dur. Amendement 5 : mêmes
résolutions R que le verdict RS dur (une résolution sans codes rend les paires « incomplet ») ;
les codes d'une résolution sont lus sur un PRÉFIXE des répétitions retenues (r1, r1–r2, …), sinon
« incomplet » ; une classe dont les LLR ont été calibrés sur les symboles (`calib_split` ≠
`etats` dans codes/gmi.csv) retire l'émission de ce verdict à cette résolution.

Écrit multirecepteurs.md, multirecepteurs.csv (RS dur) et multirecepteurs_codes.csv (codes
souples) dans --out (défaut : <séance>/bilan/). Rien n'est extrapolé ; la nature des chiffres
(SIMULATION, mesure physique, MIXTE) est lue point par point dans run.json.
"""
import csv
import glob
import json
import math
import os
import re
import sys

RES = ["÷1", "÷1,5", "÷2", "÷3", "÷4"]
SIZES = {"÷1": "3840×2160", "÷1,5": "2560×1440", "÷2": "1920×1080", "÷3": "1280×720", "÷4": "960×540"}
# Étapes par famille (préfixe d'écran ajouté) : directes, inverses, rejeux de remplacement
# (étape source, facteur ; aucun n'est validé sur utile_final, §8.3).
FAMILIES = {
    "m": {"direct": {"÷1": "m1", "÷1,5": "m5", "÷2": "m3", "÷3": "m6", "÷4": "m7"},
          "inverse": {"÷1": "m2", "÷2": "m4"},
          "replay": {"÷1,5": ("m1", 1.5), "÷3": ("m3", 1.5), "÷4": ("m3", 2.0)}},
    "d": {"direct": {"÷1": "d1", "÷1,5": "d5", "÷2": "d3", "÷3": "d6", "÷4": "d7"},
          "inverse": {"÷1": "d2", "÷2": "d4"},
          "replay": {"÷1,5": ("d1", 1.5), "÷3": ("d3", 1.5), "÷4": ("d3", 2.0)}},
}
# Appariement de la règle §6.1 (fixé avant tout résultat ; la 2e paire par l'amendement 2).
PAIRS = [
    ("p1d2-c2-rs", ["mix248-prop-rs", "mix248-equi-rs"], "excursion inégale (témoin ± 0,5, B de P1 ± 0,2)"),
    ("p1d2-c2-rs", ["mix248-prop-b-rs"], "excursion appariée (amendement 2 : témoin aux niveaux de B)"),
    ("p1d3-c1-rs", ["mix1248-prop-rs"], "excursion inégale"),
    ("p1d3-c1-fins-rs", ["mix1248-prop-rs"], "excursion inégale"),
]
SIMPLE_BINARY = ("binary",)
SOFT_INTERLEAVES = ("aucun", "etat")
Z = 1.959963984540054
# Saturation (règle 6 de §6.1, mise en œuvre par l'amendement 5) : les deux fractions vérifiées
# ≥ 0,99 : l'écart ne vient alors que du débit brut.
SAT = 0.99


def probe_sizes(path):
    """Tailles YUV (« L×H ») annoncées par la caméra arrière principale de probe.json (même choix
    que l'application : plus petit identifiant numérique, orientée vers l'arrière, avec des tailles
    YUV) ; None si le fichier est absent ou illisible."""
    pj = load_json(path) if path else None
    if not pj:
        return None
    cams = [c for c in pj.get("cameras", []) if c.get("facing") == "back" and c.get("yuv_420_888_sizes")]
    if not cams:
        return None

    def key(c):
        try:
            return (0, int(c.get("id")))
        except (TypeError, ValueError):
            return (1, str(c.get("id")))
    cam = sorted(cams, key=key)[0]
    return {f"{s['width']}×{s['height']}" for s in cam["yuv_420_888_sizes"]}


def required_resolutions(probe):
    """R de l'amendement 5 : les cinq résolutions, moins celles dont la taille n'est pas annoncée."""
    if probe is None:
        return list(RES), []
    return [r for r in RES if SIZES[r] in probe], [r for r in RES if SIZES[r] not in probe]


def fnum(x):
    try:
        v = float(x)
        return v if v == v else None
    except (TypeError, ValueError):
        return None


def wilson_eff(p, n):
    """Wilson à 95 % d'une proportion p sur un effectif (éventuellement non entier) n."""
    if not n or n <= 0 or p is None:
        return (float("nan"), float("nan"))
    p = min(1.0, max(0.0, p))
    d = 1 + Z * Z / n
    c = (p + Z * Z / (2 * n)) / d
    h = Z * math.sqrt(p * (1 - p) / n + Z * Z / (4 * n * n)) / d
    return (max(0.0, c - h), min(1.0, c + h))


def wilson(k, n):
    return wilson_eff(k / n, n) if n else (float("nan"), float("nan"))


def kish(clusters):
    """Intervalle par grappes de Kish (amendement 1, NON conservateur) : même formule que
    `analyze::cluster_wilson95`."""
    cl = [(min(k, n), n) for k, n in clusters if n > 0]
    big = sum(n for _, n in cl)
    if big <= 0:
        return (float("nan"), float("nan"), 0.0)
    m = len(cl)
    p = sum(k for k, _ in cl) / big
    if m < 2:
        neff = 1.0
    else:
        v = m / (m - 1) * sum((k - p * n) ** 2 for k, n in cl) / (big * big)
        vb = p * (1 - p) / big
        neff = big if v <= vb else min(big, max(m, p * (1 - p) / v))
    lo, hi = wilson_eff(p, neff)
    return (lo, hi, neff)


def min_states(a, b):
    """États par émission qu'il faudrait (mêmes fractions, intervalle par états) pour que a soit
    significativement meilleure que b ; None au-delà de 5 000."""
    pa, pb = a["frac"], b["frac"]
    if pa is None or pb is None:
        return None
    for m in range(2, 5001):
        if a["full"] * wilson_eff(pa, m)[0] > b["full"] * wilson_eff(pb, m)[1]:
            return m
    return None


def read_csv(p):
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(fh))


def load_json(p):
    if not os.path.exists(p):
        return None
    with open(p, encoding="utf-8") as fh:
        return json.load(fh)


def nature_of(adir):
    """Nature des chiffres d'un dossier d'analyse : run.json du dossier ou de son parent."""
    for d in (adir, os.path.dirname(os.path.normpath(adir))):
        rj = load_json(os.path.join(d, "run.json"))
        if rj is not None:
            mode = rj.get("mode")
            if mode == "simulate":
                return "SIMULATION"
            if mode == "capture":
                return "mesure physique"
            return f"mode « {mode} » inconnu"
    return None


def fmt(v, nd=1):
    if v is None or v != v:
        return "-"
    return f"{v:,.{nd}f}".replace(",", " ").replace(".", ",")


# --------------------------------------------------------------------------- RS dur (amendement 3)

def coded_details(report_path):
    """{étiquette: (octets utiles par bloc, grappes [(k, n)] ou None)} depuis report.json."""
    out = {}
    rep = load_json(report_path)
    for c in (rep or {}).get("conditions", []):
        cd = c.get("coded") or {}
        if cd.get("payload_per_block"):
            sb = cd.get("state_blocks")
            out[c["label"]] = (cd["payload_per_block"],
                               None if sb is None else [(int(x[1]), int(x[2])) for x in sb])
    return out


def dir_record(row, label, details, dur):
    """Contribution d'UN dossier (une répétition) : ligne conditions.csv ou multires.csv."""
    info = fnum(row.get("information_bit_s"))
    rec = {"modulation": row["modulation"], "info": info, "dur": dur}
    disp = fnum(row.get("blocks_displayed"))
    if not (disp and dur):
        return rec
    pl, cl = details.get(label, (187, None))
    k = int(fnum(row.get("blocks_unique_verified")) or 0)
    n = int(disp)
    m_eff = fnum(row.get("m_eff"))
    if cl is not None and sum(x[1] for x in cl) == n:
        s2 = float(sum(x[1] ** 2 for x in cl))
    elif m_eff:
        s2 = n * n / m_eff
    else:
        s2 = None  # analyse antérieure à l'amendement 3 : pas d'intervalle par états
    rec.update({"k": k, "n": n, "s2": s2, "pl": pl, "clusters": cl,
                "states": fnum(row.get("state_clusters")),
                "kish_csv": (fnum(row.get("verified_fraction_cluster_ci95_lo")),
                             fnum(row.get("verified_fraction_cluster_ci95_hi")))})
    return rec


def cumulate(parts):
    """Point cumulé de plusieurs répétitions d'une même émission à une même résolution."""
    parts = [p for p in parts if p]
    if not parts:
        return None
    dur = sum(p["dur"] or 0.0 for p in parts)
    infos = [(p["info"], p["dur"]) for p in parts if p["info"] is not None and p["dur"]]
    rec = {"modulation": parts[0]["modulation"], "reps": len(parts), "duration_s": dur,
           "information_kio_s": (sum(i * d for i, d in infos) / sum(d for _, d in infos) / 8192)
           if infos else None}
    coded = [p for p in parts if "k" in p]
    if not coded or len(coded) != len(parts) or not dur:
        return rec
    pl = coded[0]["pl"]
    k = sum(p["k"] for p in coded)
    n = sum(p["n"] for p in coded)
    full = n * pl / dur / 1024
    rec.update({"u": k * pl / dur / 1024, "unique": k, "displayed": n, "full": full,
                "frac": k / n if n else None})
    lo_b, hi_b = wilson(k, n)
    rec["lo_blocks"], rec["hi_blocks"] = lo_b * full, hi_b * full
    if all(p["s2"] is not None for p in coded):
        s2 = sum(p["s2"] for p in coded)
        m_eff = n * n / s2
        lo, hi = wilson_eff(k / n, m_eff)
        rec.update({"states_ok": True, "m_eff": m_eff, "lo": lo * full, "hi": hi * full})
    else:
        rec.update({"states_ok": False, "m_eff": None, "lo": float("nan"), "hi": float("nan")})
    states = [p["states"] for p in coded]
    rec["states"] = int(sum(states)) if all(s is not None for s in states) else None
    if all(p["clusters"] is not None for p in coded):
        klo, khi, neff = kish([c for p in coded for c in p["clusters"]])
    elif len(coded) == 1 and None not in coded[0]["kish_csv"]:
        klo, khi = coded[0]["kish_csv"]
        neff = None
    else:
        klo = khi = neff = None
    rec["kish_lo"] = None if klo is None else klo * full
    rec["kish_hi"] = None if khi is None else khi * full
    rec["n_eff"] = neff
    return rec


def load_direct(adir):
    det = coded_details(os.path.join(adir, "report.json"))
    return {c["label"]: dir_record(c, c["label"], det, fnum(c.get("duration_s")))
            for c in read_csv(os.path.join(adir, "conditions.csv"))}


def load_replay(step_dir, factor):
    """{étiquette: contribution} depuis multires.csv (étage « * ») d'une étape, durées de
    l'analyse directe (pas de grappes par état dans multires.csv : m_eff de la colonne)."""
    direct = {c["label"]: fnum(c.get("duration_s"))
              for c in read_csv(os.path.join(step_dir, "analyse", "conditions.csv"))}
    det = {lab: (v[0], None) for lab, v in coded_details(
        os.path.join(step_dir, "analyse", "report.json")).items()}
    out = {}
    for m in read_csv(os.path.join(step_dir, "multires", "multires.csv")):
        if m.get("stage") != "*" or abs((fnum(m.get("factor")) or 0) - factor) > 1e-6:
            continue
        out[m["label"]] = dir_record(m, m["label"], det, direct.get(m["label"]))
    return out


def rs_points(dirs, replay=None):
    """{étiquette: point cumulé} pour une résolution : dossiers d'analyse (répétitions). Une
    émission absente de l'une des répétitions n'a pas de point (amendement 5) : enregistrement
    sans « u », avec la liste des répétitions où elle manque."""
    parts = [load_replay(*replay)] if replay else [load_direct(d) for d in dirs]
    labels = list(dict.fromkeys(lab for p in parts for lab in p))
    out = {}
    for lab in labels:
        absent = [i + 1 for i, p in enumerate(parts) if lab not in p]
        present = [p[lab] for p in parts if lab in p]
        if absent:
            out[lab] = {"modulation": present[0]["modulation"], "absent_in": absent,
                        "reps": len(parts)}
        else:
            out[lab] = cumulate(present)
    return out


# --------------------------------------------------------------------------- codes souples (amendement 4)

def codes_dir(adir):
    return os.path.join(os.path.dirname(os.path.normpath(adir)), "codes")


def has_codes(adir):
    return os.path.exists(os.path.join(codes_dir(adir), "codes_states.csv"))


def codes_origin(adir):
    """« distant » si les codes ont été calculés sur la machine de calcul (`vqremote.sh codes`,
    codes/remote.json), sinon « local ». Les fichiers lus sont les mêmes dans les deux cas."""
    return "distant" if os.path.exists(os.path.join(codes_dir(adir), "remote.json")) else "local"


def soft_points(dirs, info=None):
    """{étiquette: point} des codes souples (validation croisée à deux plis par parité d'état,
    toutes répétitions) ; dossiers d'analyse (dans l'ordre des répétitions) dont le frère `codes/`
    contient codes_states.csv. Amendement 5 : seules comptent les répétitions d'un PRÉFIXE (r1, r1–r2,
    …) ; des codes hors préfixe rendent la résolution incomplète (`info["prefix_ok"]` faux, aucun
    point) ; une émission absente des codes d'une répétition du préfixe, ou dont une classe a été
    calibrée sur les symboles (gmi.csv → calib_split ≠ etats), n'a pas de point."""
    info = {} if info is None else info
    flags = [has_codes(d) for d in dirs]
    k = 0
    while k < len(flags) and flags[k]:
        k += 1
    info.update({"with_codes": sum(flags), "prefix": k, "reps": len(dirs),
                 "prefix_ok": not any(flags[k:]), "excluded": {}})
    if not info["prefix_ok"]:
        return {}
    dirs = list(dirs[:k])
    groups = {}      # (étiquette, classe, il, code) -> lignes
    order = []       # (il, code) dans l'ordre du fichier
    kbits = {}
    durs = {}        # étiquette -> durée cumulée
    used = {}        # étiquette -> répétitions avec codes
    calib = {}       # étiquette -> valeurs de calib_split rencontrées
    for rep, adir in enumerate(dirs):
        cdir = codes_dir(adir)
        rows = read_csv(os.path.join(cdir, "codes_states.csv"))
        for g in read_csv(os.path.join(cdir, "gmi.csv")):
            if g.get("calib_split"):
                calib.setdefault(g["label"], set()).add(g["calib_split"])
        if not rows:
            continue
        conds = read_csv(os.path.join(cdir, "analyse", "conditions.csv")) or \
            read_csv(os.path.join(adir, "conditions.csv"))
        dmap = {c["label"]: fnum(c.get("duration_s")) for c in conds}
        lost_idx = {}
        seen_labels = set()
        for r in rows:
            if r["interleave"] not in SOFT_INTERLEAVES:
                continue
            lab = r["label"]
            seen_labels.add(lab)
            key = (lab, r["class"], r["interleave"], r["code"])
            kbits[(r["interleave"], r["code"])] = (int(r["k_bits"]), int(r["n_bits"]))
            if (r["interleave"], r["code"]) not in order:
                order.append((r["interleave"], r["code"]))
            if r["observed"] == "1":
                st = int(r["state_first"])
                cluster, fold = (rep, st), st % 2
            else:
                j = lost_idx.get(key, 0)
                lost_idx[key] = j + 1
                cluster, fold = (rep, "perdu", j), j % 2
            groups.setdefault(key, []).append(
                (cluster, fold, int(r["blocks"]), int(r["blocks_decoded"]), int(r["ok_decoded"])))
        for lab in seen_labels:
            if dmap.get(lab):
                durs[lab] = durs.get(lab, 0.0) + dmap[lab]
                used[lab] = used.get(lab, 0) + 1
    out = {}
    labels = list(dict.fromkeys(k[0] for k in groups))
    for lab in labels:
        if used.get(lab, 0) != len(dirs):
            info["excluded"][lab] = (f"absente des codes de {len(dirs) - used.get(lab, 0)} "
                                     f"répétition(s) sur {len(dirs)}")
            continue
        if calib.get(lab, {"etats"}) != {"etats"}:
            info["excluded"][lab] = ("LLR calibrés sur les symboles (calib_split "
                                     + "/".join(sorted(calib[lab])) + ")")
            continue
        classes = list(dict.fromkeys(k[1] for k in groups if k[0] == lab))
        if len(classes) > 1:
            classes = [c for c in classes if c != "*"]
        # Blocs corrects estimés par ligne (LDPC échantillonnés : taux du flux, sinon du pli).
        est = {}
        for key, rows in groups.items():
            if key[0] != lab:
                continue
            tot = {f: [0, 0] for f in (0, 1)}
            for _, f, _, dec, ok in rows:
                tot[f][0] += ok
                tot[f][1] += dec
            est[key] = [(cl, f, b, (ok / dec * b) if dec else
                         (tot[f][0] / tot[f][1] * b if tot[f][1] else 0.0))
                        for cl, f, b, dec, ok in rows]
        choice = {}
        clusters = {}
        for c in classes:
            cands = [(il, code) for (il, code) in order if (lab, c, il, code) in est]
            for ev in (0, 1):
                sel = 1 - ev
                score = {ic: sum(x[3] for x in est[(lab, c) + ic] if x[1] == sel) * kbits[ic][0]
                         for ic in cands}
                best = max(cands, key=lambda ic: score[ic]) if cands else None
                default = False
                if best is None or score[best] <= 0:
                    # Aucun code ne décode sur la moitié de sélection : le plus robuste de la liste.
                    if not cands:
                        continue
                    best = min(cands, key=lambda ic: (kbits[ic][0] / kbits[ic][1], kbits[ic][1]))
                    default = True
                choice[(c, ev)] = (best, default)
                kb = kbits[best][0]
                for cl, f, b, ok in est[(lab, c) + best]:
                    if f != ev:
                        continue
                    y, ymax = clusters.get(cl, (0.0, 0.0))
                    clusters[cl] = (y + ok * kb / 8, ymax + b * kb / 8)
        dur = durs.get(lab)
        if not dur or not clusters:
            continue
        ys = sum(y for y, _ in clusters.values())
        yt = sum(m for _, m in clusters.values())
        y2 = sum(m * m for _, m in clusters.values())
        full = yt / dur / 1024
        rec = {"u": ys / dur / 1024, "full": full, "frac": ys / yt if yt else None,
               "clusters": len(clusters), "reps": used.get(lab, 0), "classes": classes,
               "choice": choice, "duration_s": dur}
        if yt > 0:
            m_eff = yt * yt / y2
            lo, hi = wilson_eff(ys / yt, m_eff)
            rec.update({"m_eff": m_eff, "lo": lo * full, "hi": hi * full, "states_ok": True})
        else:
            rec.update({"m_eff": 0.0, "lo": 0.0, "hi": 0.0, "states_ok": True})
        out[lab] = rec
    return out


# --------------------------------------------------------------------------- règle (commune)

def better(a, b):
    """a significativement meilleure que b (intervalles par états disjoints) ; un point absent
    n'est jamais ni meilleur ni pire : l'appelant doit vérifier la complétude."""
    return a is not None and b is not None and a["lo"] > b["hi"]


def saturated(a, b):
    """Règle 6 de §6.1 (amendement 5) : les deux émissions décodent (presque) tous leurs blocs."""
    fa, fb = a.get("frac"), b.get("frac")
    return fa is not None and fb is not None and fa >= SAT and fb >= SAT


def judge(data, validated, inv, mod, missing_r=()):
    """Frontières, dominations et verdicts des paires. `data` : {r: {étiquette: point}} ;
    `validated` : résolutions de R qui ont un point direct valide ; `missing_r` : résolutions de R
    qui n'en ont pas (amendement 5 : toutes les paires « incomplet ») ; `inv` : {r: {étiquette:
    point}} (ordre inverse)."""
    res = list(data)

    def pt(lab, r):
        rec = data[r].get(lab)
        return rec if rec and "u" in rec else None

    labels = []
    for r in res:
        for lab, rec in data[r].items():
            if rec and "u" in rec and lab not in labels:
                labels.append(lab)
    missing = {lab: [r for r in validated if pt(lab, r) is None] for lab in labels}
    complete = [lab for lab in labels if not missing[lab]]

    def win_at(a, b):
        """Résolutions où a est significativement meilleure que b, hors saturation (règle 6)."""
        return [r for r in validated if better(pt(a, r), pt(b, r)) and not saturated(pt(a, r), pt(b, r))]

    def ahead_at(a, b):
        """Résolutions où b est devant a EN VALEUR (écart significatif ou non)."""
        return [r for r in validated if pt(a, r) is not None and pt(b, r) is not None
                and pt(b, r)["u"] > pt(a, r)["u"] + 1e-9]

    def dom_status(a, b):
        """« oui » si a domine b (amendement 5) ; « non établie » si a est significativement
        meilleure quelque part et jamais pire, mais derrière b en valeur ailleurs ; sinon « non »."""
        if missing[a] or missing[b] or not validated:
            return "non"
        win = win_at(a, b)
        lose = any(better(pt(b, r), pt(a, r)) for r in validated)
        if not win or lose:
            return "non"
        return "non établie" if ahead_at(a, b) else "oui"

    def dominates(a, b):
        return dom_status(a, b) == "oui"

    def partial_dominates(a, b):
        common = [r for r in validated if pt(a, r) is not None and pt(b, r) is not None]
        return (any(better(pt(a, r), pt(b, r)) and not saturated(pt(a, r), pt(b, r)) for r in common)
                and not any(better(pt(b, r), pt(a, r)) for r in common))

    def dominates_values(a, b):
        if missing[a] or missing[b] or not validated:
            return False
        ge = all(pt(a, r)["u"] >= pt(b, r)["u"] for r in validated)
        gt = any(pt(a, r)["u"] > pt(b, r)["u"] for r in validated)
        return ge and gt

    dom = {b: [a for a in complete if a != b and dominates(a, b)] for b in complete}
    unproven = {b: [(a, ahead_at(a, b)) for a in complete if a != b and dom_status(a, b) == "non établie"]
                for b in complete}
    domv = {b: [a for a in complete if a != b and dominates_values(a, b)] for b in complete}
    prudent = [lab for lab in complete if not dom[lab]]
    values = [lab for lab in complete if not domv[lab]]

    def drift(lab):
        out = []
        for r, ipts in inv.items():
            d = pt(lab, r)
            i = ipts.get(lab)
            i = i if i and "u" in i else None
            if d is None or i is None:
                out.append((r, "contrôle impossible (point absent)"))
            elif better(d, i) or better(i, d):
                out.append((r, f"dérive : direct {fmt(d['u'])} [{fmt(d['lo'])} ; {fmt(d['hi'])}], "
                               f"inverse {fmt(i['u'])} [{fmt(i['lo'])} ; {fmt(i['hi'])}]"))
        return out

    verdicts = []
    for p1, wits, scope in PAIRS:
        if p1 not in labels and not any(w in labels for w in wits):
            continue
        members = [p1] + wits
        absent = {m: (missing[m] if m in missing else list(validated)) for m in members}
        absent = {m: rs for m, rs in absent.items() if rs}
        drifts = {m: drift(m) for m in members if m in labels}
        real_drift = {m: [x for x in v if x[1].startswith("dérive")] for m, v in drifts.items()}
        real_drift = {m: v for m, v in real_drift.items() if v}
        no_control = {m: [x[0] for x in v if not x[1].startswith("dérive")] for m, v in drifts.items()}
        no_control = {m: v for m, v in no_control.items() if v}
        detail, beaten_by, qualif = [], [], ""
        if not validated:
            verdict = "incomplet (aucune résolution retenue pour le verdict)"
        elif real_drift:
            verdict = "suspendu (dérive entre ordres direct et inverse : " + " ; ".join(
                f"`{m}` en {', '.join(x[0] for x in v)}" for m, v in real_drift.items()) + ")"
        elif absent:
            verdict = "incomplet (" + " ; ".join(
                f"pas de point pour `{m}` en {', '.join(rs)}" for m, rs in absent.items()) + ")"
        elif missing_r:
            verdict = ("incomplet (pas de capture directe valide en " + ", ".join(missing_r)
                       + " : amendement 5)")
        else:
            beaten_by = list(dom[p1])
            mux = [x for x in wits if x in complete and dominates(x, p1)]
            simple = [x for x in complete if mod.get(x) in SIMPLE_BINARY and dominates(x, p1)]
            wins_all = all(dominates(p1, w) for w in wits) and not beaten_by
            unchecked = [x for x in labels if x not in complete and partial_dominates(x, p1)]
            if wins_all and unchecked:
                verdict = ("incomplet (P1 domine ses témoins, mais " + ", ".join(f"`{x}`" for x in unchecked)
                           + " pourrai(en)t la dominer : point(s) manquant(s))")
            elif wins_all:
                verdict = "P1 sert mieux plusieurs résolutions que le multiplexage"
            elif mux:
                verdict = "le multiplexage suffit (dominée par " + ", ".join(f"`{x}`" for x in mux) + ")"
            elif simple:
                verdict = ("dominée par un binaire simple (" + ", ".join(f"`{x}`" for x in simple)
                           + ") : ni P1 ni le multiplexage")
            else:
                verdict = "non tranché"
                parts = []
                for w in wits:
                    pw, wp = win_at(p1, w), win_at(w, p1)
                    if pw and wp:
                        parts.append(f"contre `{w}` : compromis établi (P1 en {', '.join(pw)} ; "
                                     f"témoin en {', '.join(wp)})")
                    else:
                        open_r = [r for r in validated if r not in pw and r not in wp
                                  and abs(pt(p1, r)["u"] - pt(w, r)["u"]) > 1e-9]
                        sig = ([f"P1 significativement devant en {', '.join(pw)}"] if pw else []) + \
                              ([f"témoin significativement devant en {', '.join(wp)}"] if wp else [])
                        parts.append(f"contre `{w}` : " + ", ".join(
                            sig + ["puissance insuffisante" + (f" en {', '.join(open_r)}" if open_r else "")]))
                qualif = " - " + " ; ".join(parts)
        for w in wits:
            if w not in labels or p1 not in labels:
                continue
            pb = [r for r in validated if better(pt(p1, r), pt(w, r))]
            wb = [r for r in validated if better(pt(w, r), pt(p1, r))]
            eq = [r for r in validated if r not in pb and r not in wb and pt(p1, r) and pt(w, r)]
            na = [r for r in validated if not (pt(p1, r) and pt(w, r))]
            sat = [r for r in pb + wb if saturated(pt(p1, r), pt(w, r))]
            need = {}
            for r in eq:
                a, b = pt(p1, r), pt(w, r)
                if a.get("frac") is None or b.get("frac") is None or abs(a["u"] - b["u"]) < 1e-9:
                    continue
                hi_, lo_ = (a, b) if a["u"] > b["u"] else (b, a)
                need[r] = ("P1" if hi_ is a else "témoin", min_states(hi_, lo_))
            detail.append((w, pb, wb, eq, na, need, sat))
        verdicts.append({"p1": p1, "witnesses": wits, "scope": scope, "verdict": verdict,
                         "qualif": qualif, "detail": detail, "beaten_by": beaten_by,
                         "unproven": unproven.get(p1, []) if p1 in complete else [],
                         "no_control": no_control, "drifts": real_drift})
    return {"labels": labels, "missing": missing, "complete": complete, "dom": dom,
            "unproven": unproven, "prudent": prudent, "values": values, "verdicts": verdicts}


# --------------------------------------------------------------------------- séance

def rep_number(rj, d):
    """Numéro de répétition : run.json → repetition, sinon nom du dossier (« <étape>-rN… »)."""
    if rj.get("repetition"):
        return int(rj["repetition"])
    m = re.search(r"-r(\d+)(?:-|$)", os.path.basename(os.path.normpath(d)))
    return int(m.group(1)) if m else 1


def runs_of(session, step):
    """Dossiers d'analyse retenus d'une étape : TOUTE capture analysée et non ÉCHEC (amendement 5 :
    une capture refaite ne remplace que si la première était en ÉCHEC - celle-ci est alors écartée
    pour son ÉCHEC) ; rend [(répétition, dossier d'étape)] triés par répétition puis par date de
    capture, et la liste des dossiers écartés."""
    runs, dropped = [], []
    for rp in sorted(glob.glob(os.path.join(session, "*", "run.json"))):
        d = os.path.dirname(rp)
        rj = load_json(rp) or {}
        if rj.get("step") != step:
            continue
        if not os.path.exists(os.path.join(d, "analyse", "conditions.csv")):
            dropped.append((d, "pas d'analyse"))
            continue
        chk = load_json(os.path.join(d, "check.json")) or {}
        if chk.get("verdict") == "ÉCHEC":
            dropped.append((d, "ÉCHEC"))
            continue
        runs.append((rep_number(rj, d), rj.get("captured_unix") or 0, d))
    runs.sort(key=lambda x: (x[0], x[1], x[2]))
    return [(r, d) for r, _, d in runs], dropped


def collect(session, etapes, ecran):
    points, inverse, dropped = {}, {}, []
    for r in RES:
        dirs, labels = [], []
        for fam in etapes:
            step = f"{ecran}-{FAMILIES[fam]['direct'][r]}"
            runs, drop = runs_of(session, step)
            dropped += drop
            reps = [rep for rep, _ in runs]
            for rep, d in runs:
                dirs.append(os.path.join(d, "analyse"))
                labels.append(f"{step}" + (f" r{rep}" if rep > 1 else "")
                              + (f" [{os.path.basename(d)}]" if reps.count(rep) > 1 else ""))
        if dirs:
            points[r] = {"kind": "direct", "dirs": dirs, "validated": True,
                         "label": "direct (" + ", ".join(labels) + ")"}
            continue
        for fam in etapes:
            rp = FAMILIES[fam]["replay"].get(r)
            if not rp:
                continue
            step = f"{ecran}-{rp[0]}"
            runs, _ = runs_of(session, step)
            if runs and os.path.exists(os.path.join(runs[0][1], "multires", "multires.csv")):
                points[r] = {"kind": "replay", "dir": runs[0][1], "factor": rp[1], "validated": False,
                             "label": f"rejeu ÷{rp[1]:g} de {step}".replace(".", ",")}
                break
    for r in RES:
        dirs = []
        for fam in etapes:
            step = FAMILIES[fam]["inverse"].get(r)
            if not step:
                continue
            runs, drop = runs_of(session, f"{ecran}-{step}")
            dropped += drop
            dirs += [os.path.join(d, "analyse") for _, d in runs]
        if dirs:
            inverse[r] = dirs
    return points, inverse, dropped


def evaluate(points, inverse=None, required=None, r_note=""):
    """Applique les deux verdicts. `points` : {résolution: source}, source = dict(kind, dirs |
    dir+factor, validated, label, nature?) ; `inverse` : {résolution: [dossiers d'analyse]} ;
    `required` : ensemble R de l'amendement 5 (défaut : les cinq résolutions)."""
    inverse = inverse or {}
    required = list(RES) if required is None else [r for r in RES if r in required]
    res = [r for r in RES if r in points]
    data, soft, soft_info, natures = {}, {}, {}, {}
    for r in res:
        src = points[r]
        if src["kind"] == "direct":
            data[r] = rs_points(src["dirs"])
            soft_info[r] = {}
            soft[r] = soft_points(src["dirs"], soft_info[r])
        else:
            data[r] = rs_points([], replay=(src["dir"], src["factor"]))
            soft[r] = {}
        natures[r] = src.get("nature") or "nature non précisée"
    inv = {r: rs_points(d) for r, d in inverse.items() if r in res}
    inv_soft = {r: soft_points(d) for r, d in inverse.items() if r in res}
    states_ok = {r: all(rec.get("states_ok", False) for rec in data[r].values() if rec and "u" in rec)
                 for r in res}
    validated = [r for r in res if r in required and points[r]["validated"] and states_ok[r]
                 and any(rec and "u" in rec for rec in data[r].values())]
    missing_r = [r for r in required if r not in validated]
    mod = {}
    for r in res:
        for lab, rec in data[r].items():
            if rec:
                mod.setdefault(lab, rec["modulation"])
    rs = judge(data, validated, inv, mod, missing_r)
    # Amendement 5 : mêmes résolutions que le verdict RS dur ; une résolution sans codes (ou aux
    # codes hors préfixe des répétitions) laisse toutes les émissions sans point → « incomplet ».
    soft_validated = list(validated)
    soft_inv = {r: v for r, v in inv_soft.items() if v}
    sj = judge({r: soft[r] for r in res}, soft_validated, soft_inv, mod, missing_r)
    return {"res": res, "data": data, "soft": soft, "soft_info": soft_info, "natures": natures,
            "validated": validated, "required": required, "missing_r": missing_r, "r_note": r_note,
            "soft_validated": soft_validated, "mod": mod, "rs": rs, "sj": sj, "points": points,
            "states_ok": states_ok, "inverse": sorted(inv, key=RES.index),
            "soft_inverse": sorted(soft_inv, key=RES.index)}


# --------------------------------------------------------------------------- rendu

def render_judgement(md, ev, j, validated, title_scope):
    md.append("Frontière sur les valeurs (sans intervalles, pour information) : "
              + (", ".join(f"`{x}`" for x in j["values"]) or "-") + ".")
    md.append("")
    md.append("**Frontière prudente** (dominance à intervalles par états disjoints, émissions complètes, "
              "résolutions retenues " + (", ".join(validated) or "aucune") + ") : "
              + (", ".join(f"`{x}`" for x in j["prudent"]) or "-") + ".")
    md.append("")
    for lab in j["complete"]:
        if j["dom"][lab]:
            md.append(f"- `{lab}` dominée par " + ", ".join(f"`{x}`" for x in j["dom"][lab]) + ".")
    for lab in j["complete"]:
        for a, rs_ in j["unproven"].get(lab, []):
            md.append(f"- domination de `{lab}` par `{a}` NON ÉTABLIE (amendement 5) : `{lab}` est devant "
                      f"en valeur en {', '.join(rs_)}, écart non significatif (puissance insuffisante).")
    inc = [lab for lab in j["labels"] if j["missing"][lab]]
    if inc:
        md.append("")
        md.append("**Émissions incomplètes** (aucun point à une résolution retenue : ni dominantes ni "
                  "dominées) : " + " ; ".join(f"`{x}` ({', '.join(j['missing'][x])})" for x in inc) + ".")
    md.append("")
    for v in j["verdicts"]:
        md.append(f"### `{v['p1']}` contre " + ", ".join(f"`{w}`" for w in v["witnesses"])
                  + f" - {v['scope']} - {title_scope}")
        md.append("")
        absent_res = [r for r in ev["required"] if r not in validated]
        excluded = [r for r in RES if r not in ev["required"]]
        scope = f"sur {', '.join(validated) or 'aucune résolution'}"
        if absent_res:
            scope += f" ; SANS {', '.join(absent_res)} (pas de capture directe valide, ou rejeu non validé)"
        if excluded:
            scope += f" ; hors de R : {', '.join(excluded)} ({ev['r_note']})"
        md.append(f"Verdict : **{v['verdict']}**{v['qualif']} ({scope}).")
        md.append("")
        for w, pb, wb, eq, na, need, sat in v["detail"]:
            line = (f"- contre `{w}` : P1 significativement meilleure en {', '.join(pb) or 'aucune'} ; "
                    f"témoin significativement meilleur en {', '.join(wb) or 'aucune'} ; "
                    f"intervalles qui se chevauchent en {', '.join(eq) or 'aucune'}")
            if sat:
                line += (f" ; saturation (fractions ≥ {fmt(SAT, 2)}, écart dû au seul débit brut, règle 6 : "
                         f"ne compte pas pour une domination) en {', '.join(sat)}")
            if na:
                line += f" ; SANS DONNÉE en {', '.join(na)}"
            md.append(line + ".")
            if need:
                md.append("  États par émission qu'il faudrait, si les fractions observées se "
                          "maintenaient (CALCUL) : " + " ; ".join(
                              f"{r} : {who} devant, {m if m else '> 5 000'}" for r, (who, m) in need.items())
                          + ".")
        if v["beaten_by"]:
            md.append(f"- `{v['p1']}` est dominée par " + ", ".join(f"`{x}`" for x in v["beaten_by"]) + ".")
        for m, rs in v["no_control"].items():
            md.append(f"- contrôle de dérive impossible pour `{m}` en {', '.join(rs)} (point absent).")
        for m, ds in v["drifts"].items():
            for r, cause in ds:
                md.append(f"- `{m}` en {r} : {cause}.")
        md.append("")


def render(ev):
    res, data, points, soft = ev["res"], ev["data"], ev["points"], ev["soft"]
    nat = sorted(set(ev["natures"].values()))
    nature = nat[0] if len(nat) == 1 else "MIXTE"

    def status(r):
        if not points[r]["validated"]:
            return "NON VALIDÉ (exclu du verdict)"
        if not ev["states_ok"][r]:
            return "sans intervalle par états (analyse antérieure à l'amendement 3 : exclu du verdict)"
        return "retenu pour le verdict"

    md = [f"# Multirésolution : P1 contre multiplexage spatial (règle MODULATIONS.md §6.1) - {nature}", ""]
    md.append("Résolutions : " + " ; ".join(
        f"{r} ({SIZES[r]}) : {points[r]['label']}, {ev['natures'][r]}, {status(r)}" for r in res) + ".")
    md.append("")
    req = ev["required"]
    md.append("Résolutions exigées R (amendement 5) : " + ", ".join(req)
              + (f" ({ev['r_note']})" if ev["r_note"] else "")
              + (" ; SANS point direct valide en " + ", ".join(ev["missing_r"])
                 + " : toutes les paires sortent « incomplet »" if ev["missing_r"] else "") + ".")
    md.append("")
    md.append("Contrôle de dérive (ordre inverse, règle 1) : "
              + (", ".join(ev["inverse"]) if ev["inverse"] else "aucun ordre inverse fourni")
              + " ; jamais en ÷1,5, ÷3, ÷4 (pas de capture inverse prévue à ces tailles).")
    md.append("")
    md.append("## Verdict RS(255,191) dur (amendement 3 : intervalle conservateur par états)")
    md.append("")
    md.append("`utile_final` en Kio/s (répétitions cumulées), intervalle à 95 % CONSERVATEUR PAR ÉTATS "
              "(Wilson sur m_eff grappes) entre crochets ; entre parenthèses : blocs uniques vérifiés / "
              "affichés, m_eff, répétitions.")
    md.append("")
    md.append("| Émission | modulation | " + " | ".join(f"{r} ({SIZES[r]})" for r in res) + " |")
    md.append("|---|---|" + "---|" * len(res))
    rows = []

    def pt(lab, r):
        rec = data[r].get(lab)
        return rec if rec and "u" in rec else None

    table_labels = list(ev["rs"]["labels"]) + list(dict.fromkeys(
        lab for r in res for lab, rec in data[r].items()
        if rec and rec.get("absent_in") and lab not in ev["rs"]["labels"]))
    for lab in table_labels:
        cells = []
        for r in res:
            p = pt(lab, r)
            if p is None:
                ab = (data[r].get(lab) or {}).get("absent_in")
                cells.append(f"ABSENT de la répétition {', '.join(map(str, ab))} sur {data[r][lab]['reps']}"
                             if ab else ("ABSENT" if r in ev["validated"] else "-"))
                continue
            m = "?" if p.get("m_eff") is None else fmt(p["m_eff"])
            cells.append(f"{fmt(p['u'])} [{fmt(p['lo'])} ; {fmt(p['hi'])}] "
                         f"({p['unique']}/{p['displayed']} ; m_eff {m} ; {p['reps']} rép.)")
            rows.append({"resolution": r, "capteur": SIZES[r], "source": points[r]["label"],
                         "nature": ev["natures"][r], "valide": r in ev["validated"], "label": lab,
                         "modulation": ev["mod"].get(lab, ""), "repetitions": p["reps"],
                         "utile_kio_s": f"{p['u']:.3f}",
                         "ic95_etats_bas_kio_s": f"{p['lo']:.3f}", "ic95_etats_haut_kio_s": f"{p['hi']:.3f}",
                         "m_eff": "" if p.get("m_eff") is None else f"{p['m_eff']:.2f}",
                         "etats": "" if p.get("states") is None else p["states"],
                         "ic95_kish_bas_kio_s": "" if p.get("kish_lo") is None else f"{p['kish_lo']:.3f}",
                         "ic95_kish_haut_kio_s": "" if p.get("kish_hi") is None else f"{p['kish_hi']:.3f}",
                         "n_eff_kish": "" if p.get("n_eff") is None else f"{p['n_eff']:.2f}",
                         "ic95_blocs_bas_kio_s": f"{p['lo_blocks']:.3f}",
                         "ic95_blocs_haut_kio_s": f"{p['hi_blocks']:.3f}",
                         "blocs_uniques": p["unique"], "blocs_affiches": p["displayed"],
                         "debit_fraction_1_kio_s": f"{p['full']:.3f}"})
        md.append(f"| `{lab}` | {ev['mod'].get(lab, '')} | " + " | ".join(cells) + " |")
    md.append("")
    md.append("Pour information, intervalle par grappes de Kish de l'amendement 1 - **NON CONSERVATEUR** "
              "(retombe sur l'intervalle par blocs quand aucune hétérogénéité n'est observée ; jamais "
              "utilisé pour un verdict) :")
    md.append("")
    md.append("| Émission | " + " | ".join(res) + " |")
    md.append("|---|" + "---|" * len(res))
    for lab in ev["rs"]["labels"]:
        cells = []
        for r in res:
            p = pt(lab, r)
            cells.append("-" if p is None or p.get("kish_lo") is None
                         else f"[{fmt(p['kish_lo'])} ; {fmt(p['kish_hi'])}]")
        md.append(f"| `{lab}` | " + " | ".join(cells) + " |")
    md.append("")
    render_judgement(md, ev, ev["rs"], ev["validated"], "RS dur")

    md.append("## Verdict à codes souples (amendement 4 : meilleur code par classe, validation croisée)")
    md.append("")
    sv = ev["soft_validated"]
    if not any(soft[r] for r in res):
        md.append("Aucune évaluation de codes (`<étape>/codes/codes_states.csv`, `vqlab codes` ou "
                  "`lab-run.sh --codes`) : verdict NON CALCULÉ.")
        md.append("")
    else:
        md.append("Kio/s, somme sur les classes du meilleur (code, entrelacement aucun|etat) choisi sur une "
                  "moitié des états et évalué sur l'autre (octets d'information k/8 par bloc correct, CRC "
                  "non déduit, CODES.md §2.7) ; intervalle CONSERVATEUR par états ; (m_eff ; répétitions). "
                  "Complète, sans le remplacer, le verdict RS dur. Contrôle de dérive : "
                  + (", ".join(ev["soft_inverse"]) if ev["soft_inverse"] else "aucun (pas de codes sur l'ordre inverse)")
                  + ".")
        md.append("")
        notes = []
        for r in res:
            si = ev["soft_info"].get(r)
            if not si:
                continue
            if not si["prefix_ok"]:
                notes.append(f"{r} : codes évalués sur des répétitions HORS PRÉFIXE ({si['with_codes']} "
                             f"sur {si['reps']}, la 1re n'en a pas ou une manque au milieu) : aucun point, "
                             "« incomplet » (amendement 5)")
            elif si["prefix"] == 0:
                if r in sv:
                    notes.append(f"{r} : aucune évaluation de codes : « incomplet »")
            elif si["prefix"] < si["reps"]:
                notes.append(f"{r} : codes sur les {si['prefix']} premières répétitions sur {si['reps']} "
                             "(préfixe, amendement 5)")
            for lab, why in si["excluded"].items():
                notes.append(f"{r} `{lab}` retirée : {why}")
        if notes:
            md.append("Couverture des codes : " + " ; ".join(notes) + ".")
            md.append("")
        origins = {}
        for r in res:
            for d in (ev["points"].get(r) or {}).get("dirs") or []:
                if has_codes(d):
                    o = codes_origin(d)
                    origins[o] = origins.get(o, 0) + 1
        if origins.get("distant"):
            md.append(f"Provenance des codes : {origins['distant']} évaluation(s) faite(s) sur la machine de "
                      f"calcul à partir du brut déchargé (`codes/remote.json` : binaire, commit, empreinte "
                      f"des sources, empreinte du brut), {origins.get('local', 0)} en local ; mêmes options "
                      "que `lab-run.sh --codes` (run.json). Lecture identique, aucun effet sur le verdict.")
            md.append("")
        md.append("| Émission | " + " | ".join(f"{r}" for r in res) + " |")
        md.append("|---|" + "---|" * len(res))
        for lab in ev["sj"]["labels"]:
            cells = []
            for r in res:
                p = soft[r].get(lab)
                if p is None:
                    cells.append("ABSENT" if r in sv else "-")
                else:
                    cells.append(f"{fmt(p['u'])} [{fmt(p['lo'])} ; {fmt(p['hi'])}] "
                                 f"({fmt(p['m_eff'])} ; {p['reps']} rép.)")
            md.append(f"| `{lab}` | " + " | ".join(cells) + " |")
        md.append("")
        render_judgement(md, ev, ev["sj"], sv, "codes souples")
        md.append("Codes choisis (classe : code choisi sur les états impairs → évalué sur les pairs | "
                  "choisi sur les pairs → évalué sur les impairs ; « défaut » = aucun code ne décodait sur "
                  "la moitié de sélection, le plus robuste de la liste) :")
        md.append("")
        for r in res:
            for lab, p in soft[r].items():
                parts = []
                for c in p["classes"]:
                    ch = [p["choice"].get((c, ev_)) for ev_ in (0, 1)]
                    parts.append(f"{c} : " + " | ".join(
                        "-" if x is None else f"{x[0][1]} {x[0][0]}" + (" (défaut)" if x[1] else "")
                        for x in ch))
                md.append(f"- {r} `{lab}` : " + " ; ".join(parts) + ".")
        md.append("")
    info_labels = list(dict.fromkeys(lab for r in res for lab in data[r]))
    md.append("## Information (explication, pas critère)")
    md.append("")
    md.append("`information_bit_s` en Kio/s (borne sans code, METRIQUES.md §2 ; moyenne des répétitions "
              "pondérée par la durée).")
    md.append("")
    md.append("| Condition | " + " | ".join(res) + " |")
    md.append("|---|" + "---|" * len(res))
    for lab in info_labels:
        vals = [fmt((data[r].get(lab) or {}).get("information_kio_s")) for r in res]
        md.append(f"| `{lab}` | " + " | ".join(vals) + " |")
    srows = []
    for r in res:
        for lab, p in soft[r].items():
            srows.append({"resolution": r, "capteur": SIZES[r], "valide": r in sv, "label": lab,
                          "repetitions": p["reps"], "classes": ";".join(p["classes"]),
                          "utile_kio_s": f"{p['u']:.3f}", "ic95_etats_bas_kio_s": f"{p['lo']:.3f}",
                          "ic95_etats_haut_kio_s": f"{p['hi']:.3f}", "m_eff": f"{p['m_eff']:.2f}",
                          "grappes": p["clusters"], "debit_fraction_1_kio_s": f"{p['full']:.3f}",
                          "codes": " ; ".join(
                              f"{c}:{ev_}:" + ("" if p["choice"].get((c, ev_)) is None else
                                               "/".join(p["choice"][(c, ev_)][0]))
                              for c in p["classes"] for ev_ in (0, 1))})
    return md, rows, srows


def main(argv):
    out_dir = None
    nature = None
    points = {}
    inverse = {}
    session = None
    etapes = None
    ecran = "A"
    declared = None
    probe_path = None
    seen, ignored = set(), []
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--out":
            out_dir = argv[i + 1]
            i += 2
        elif a in ("--point", "--inverse"):
            r, d = argv[i + 1].split("=", 1)
            if r not in RES:
                print(f"résolution inconnue : {r} (attendu : {', '.join(RES)})")
                return 2
            key = (a, os.path.normcase(os.path.abspath(d)))
            if key in seen:
                # Amendement 5 : un même dossier n'est compté qu'une fois (sinon m_eff double).
                ignored.append((d, "fourni deux fois, compté une fois"))
                i += 2
                continue
            seen.add(key)
            if a == "--point":
                src = points.setdefault(r, {"kind": "direct", "dirs": [], "validated": True})
                src["dirs"].append(d)
                src["label"] = "direct" + (f" ({len(src['dirs'])} répétitions)" if len(src["dirs"]) > 1 else "")
            else:
                inverse.setdefault(r, []).append(d)
            i += 2
        elif a == "--nature":
            nature = argv[i + 1]
            i += 2
        elif a == "--etapes":
            etapes = [x.strip() for x in argv[i + 1].split(",") if x.strip()]
            if any(x not in FAMILIES for x in etapes):
                print(f"--etapes : attendu m, d ou m,d (reçu {argv[i + 1]})")
                return 2
            i += 2
        elif a == "--ecran":
            ecran = argv[i + 1]
            i += 2
        elif a == "--resolutions":
            # « ÷1,5 » contient une virgule : on extrait les jetons (« ÷1,÷1,5,÷2 », « ÷1;÷3 »…).
            declared = re.findall(r"÷(?:1,5|\d+)", argv[i + 1])
            if not declared or any(x not in RES for x in declared):
                print(f"--resolutions : attendu une liste parmi {', '.join(RES)} (reçu {argv[i + 1]})")
                return 2
            i += 2
        elif a == "--probe":
            probe_path = argv[i + 1]
            i += 2
        elif a in ("-h", "--help"):
            print(__doc__)
            return 0
        else:
            session = a
            i += 1
    dropped = []
    if session and declared is not None:
        print("--resolutions n'est admis qu'en mode --point (le verdict de séance exige R, amendement 5)")
        return 2
    if session:
        if etapes is None:
            has_m = any(runs_of(session, f"{ecran}-{s}")[0] for s in FAMILIES["m"]["direct"].values())
            etapes = ["m"] if has_m else ["d"]
        p2, inv2, dropped = collect(session, etapes, ecran)
        for r, v in p2.items():
            points.setdefault(r, v)
        for r, v in inv2.items():
            inverse.setdefault(r, v)
        out_dir = out_dir or os.path.join(session, "bilan")
    if not points:
        print(__doc__)
        return 2
    for r, src in points.items():
        if nature:
            src["nature"] = nature
        else:
            dirs = src["dirs"] if src["kind"] == "direct" else [os.path.join(src["dir"], "analyse")]
            nats = sorted({nature_of(d) or "nature non précisée" for d in dirs})
            src["nature"] = nats[0] if len(nats) == 1 else "MIXTE"
    out_dir = out_dir or "."
    if probe_path is None and session and os.path.exists(os.path.join(session, "probe.json")):
        probe_path = os.path.join(session, "probe.json")
    probe = probe_sizes(probe_path)
    if probe_path and probe is None:
        print(f"probe.json illisible ou sans caméra arrière : {probe_path} (R = les cinq résolutions)")
    required, unannounced = required_resolutions(probe)
    notes = []
    if unannounced:
        notes.append("taille(s) non annoncée(s) par probe.json : " + ", ".join(SIZES[r] for r in unannounced))
    if declared is not None:
        required = [r for r in required if r in declared]
        notes.append("R RÉDUIT déclaré par l'appelant (--resolutions) : lecture manuelle, pas un verdict de séance")
    ev = evaluate(points, inverse, required, " ; ".join(notes))
    md, rows, srows = render(ev)
    dropped += ignored
    if dropped:
        md += ["", "Captures écartées : " + " ; ".join(f"{os.path.basename(d)} ({why})" for d, why in dropped) + "."]
    os.makedirs(out_dir, exist_ok=True)
    with open(os.path.join(out_dir, "multirecepteurs.md"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(md) + "\n")
    cols = ["resolution", "capteur", "source", "nature", "valide", "label", "modulation", "repetitions",
            "utile_kio_s", "ic95_etats_bas_kio_s", "ic95_etats_haut_kio_s", "m_eff", "etats",
            "ic95_kish_bas_kio_s", "ic95_kish_haut_kio_s", "n_eff_kish", "ic95_blocs_bas_kio_s",
            "ic95_blocs_haut_kio_s", "blocs_uniques", "blocs_affiches", "debit_fraction_1_kio_s"]
    with open(os.path.join(out_dir, "multirecepteurs.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=cols)
        w.writeheader()
        for r in rows:
            w.writerow(r)
    scols = ["resolution", "capteur", "valide", "label", "repetitions", "classes", "utile_kio_s",
             "ic95_etats_bas_kio_s", "ic95_etats_haut_kio_s", "m_eff", "grappes",
             "debit_fraction_1_kio_s", "codes"]
    with open(os.path.join(out_dir, "multirecepteurs_codes.csv"), "w", encoding="utf-8", newline="") as fh:
        w = csv.DictWriter(fh, fieldnames=scols)
        w.writeheader()
        for r in srows:
            w.writerow(r)
    print(f"{len(ev['rs']['labels'])} émissions codées, {len(ev['res'])} résolutions → {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
