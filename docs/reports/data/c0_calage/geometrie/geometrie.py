#!/usr/bin/env python3
"""Géométrie de la séance C0 : échelle par mode, dérive, marqueurs, synchronisation, états prolongés.

Usage : python -I -X utf8 geometrie.py [--seance D:/dev/VORQALUX/work/lab/seanceC0-20261205]
            [--neq D:/dev/VORQALUX/work/ff1/C0] [--bords <dossier des bords_<étape>.csv> (défaut : ./bords)]
            [--detail <dossier hors dépôt pour pose_images.csv>]

Lit seulement ce qui est déjà écrit dans le dossier de séance (LECTURE SEULE) :
  - <étape>/capture/<jeu>/meta.json, frames.jsonl (horodatage capteur, focus_distance, pose, ISO) ;
  - FF1 : <étape>/decode/rapport/images.csv (verrouillee, marqueurs, echelle, rms_px, bandeaux),
          etats.csv ; <étape>/tx_log.jsonl (états prolongés) ; tx_check.json ;
  - labo : <étape>/analyse/frames.csv (locked, markers, scale, rms_px, header_top/bottom, note),
           analyse/summary.txt (états affichés / vus par condition) ; tx_check.json ;
  - <étape>/status_end.json (thermique et batterie à la fin de la rafale) ;
  - décodages avec égaliseur : <neq>/<étape>-neq/rapport/etats.csv (si présents) ;
  - bords de l'écran (bords.py, MESURE sur luma.raw ; commandes : bords.sh) : <bords>/bords_<étape>.csv.
Écrit dans le dossier du script : modes.csv, derive.csv, echelle_par_seconde.csv, marqueurs.csv,
synchro.csv, prolonges.csv, images_par_etat.csv, marges.csv, controle_bords.csv, pose_incidents.csv,
pose_par_seconde.csv, transitions.csv, transitoire_debut.csv, resume.txt.

Natures : tout est MESURE (capture physique analysée telle quelle par les outils figés de la séance)
sauf les colonnes marquées CALCUL (conversions d'unité, différences, rapports).
Masque des marqueurs (crates/fast/src/layout.rs, lab/tools/seance1/cadrage.py) : bit 0 haut-gauche,
1 haut-droit, 2 bas-droit, 3 bas-gauche ; 15 = les quatre.
Unité commune de l'échelle : pixels d'une image 3840 × 2160 par pixel d'écran (« éq. 4K »), soit
l'échelle mesurée × 3840 / largeur de capture (CALCUL ; tous les modes filmés sont en 16:9).
"""
import csv
import json
import os
import re
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SEANCE = "D:/dev/VORQALUX/work/lab/seanceC0-20261205"
NEQ = "D:/dev/VORQALUX/work/ff1/C0"
BORDS = os.path.join(HERE, "bords")
DETAIL = None
# Ordre chronologique de la séance (horodatage capteur de la première image, vérifié ci-dessous).
ETAPES = ["A-reglage-cadrage-180110", "A-m1", "A-m5", "A-m3", "A-m6", "A-d3", "A-d6",
          "F-r6", "F-t3", "F-z3", "F-z3b"]
NON_FILMEES = ["A-d1", "A-d5", "F-m3", "F-z6", "F-r1-c0", "F-m5", "F-z5", "F-z6b", "A-a2"]
NOMS = {0: "haut-gauche", 1: "haut-droit", 2: "bas-droit", 3: "bas-gauche"}
SCREEN_W, SCREEN_H, MODULE = 3200, 2000, 20
POINTS = [0.0, 5.0, 10.0, 20.0, None]      # None : fin de la rafale
FENETRE = 0.5                              # s : moyenne des images verrouillées à ± 0,25 s


def opt(argv, name, default):
    if name in argv:
        i = argv.index(name)
        v = argv[i + 1]
        del argv[i:i + 2]
        return v
    return default


def jl(p):
    out = []
    with open(p, encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if line:
                out.append(json.loads(line))
    return out


def rcsv(p):
    with open(p, encoding="utf-8", newline="") as fh:
        return list(csv.DictReader(l for l in fh if not l.startswith("#")))


def wcsv(name, cols, rows):
    with open(os.path.join(HERE, name), "w", encoding="utf-8", newline="\n") as fh:
        w = csv.writer(fh, lineterminator="\n")
        w.writerow(cols)
        for r in rows:
            w.writerow(["" if v is None else v for v in r])


def f(v, nd=4):
    return None if v is None else round(v, nd)


def mask_names(m):
    return "+".join(NOMS[i] for i in range(4) if not (m >> i) & 1) or "aucun"


def capdir(st):
    base = os.path.join(SEANCE, st, "capture")
    subs = [d for d in os.listdir(base) if os.path.isdir(os.path.join(base, d))]
    return os.path.join(base, subs[0])


def load(st):
    cap = capdir(st)
    meta = json.load(open(os.path.join(cap, "meta.json"), encoding="utf-8"))
    fr = jl(os.path.join(cap, "frames.jsonl"))
    ts = {r["index"]: r["sensor_timestamp_ns"] for r in fr}
    t0 = fr[0]["sensor_timestamp_ns"]
    ff1 = st.startswith("F-")
    if ff1:
        rows = rcsv(os.path.join(SEANCE, st, "decode", "rapport", "images.csv"))
        imgs = [{"i": int(r["index"]), "t": (ts[int(r["index"])] - t0) / 1e9,
                 "lock": r["verrouillee"] == "1", "mask": int(r["marqueurs"] or 0),
                 "scale": float(r["echelle"]) if r["echelle"] else None,
                 "rms": float(r["rms_px"]) if r["rms_px"] else None,
                 "hdr": [r["bandeau_haut"], r["bandeau_bas"]], "note": ""} for r in rows]
    else:
        rows = rcsv(os.path.join(SEANCE, st, "analyse", "frames.csv"))
        imgs = [{"i": int(r["index"]), "t": (int(r["sensor_timestamp_ns"]) - t0) / 1e9,
                 "lock": r["locked"] == "1", "mask": int(r["markers"] or 0),
                 "scale": float(r["scale"]) if r["scale"] else None,
                 "rms": float(r["rms_px"]) if r["rms_px"] else None,
                 "hdr": [r["header_top"], r["header_bottom"]], "note": r.get("note", "")} for r in rows]
    st_end = json.load(open(os.path.join(SEANCE, st, "status_end.json"), encoding="utf-8"))
    txc = json.load(open(os.path.join(SEANCE, st, "tx_check.json"), encoding="utf-8"))
    return {"st": st, "meta": meta, "frames": fr, "t0": t0, "imgs": imgs, "ff1": ff1,
            "status": st_end, "txc": txc, "W": meta["width"], "H": meta["height"],
            "fps": meta["fps_target"], "k4": 3840 / meta["width"]}


def scale_at(d, t):
    """Échelle capteur moyenne des images verrouillées à ± FENETRE / 2 de t (t None : fin)."""
    L = [x for x in d["imgs"] if x["lock"] and x["scale"]]
    if not L:
        return None, 0
    if t is None:
        t = L[-1]["t"] - FENETRE / 2
    if t == 0.0:
        t = L[0]["t"] + FENETRE / 2
    sel = [x["scale"] for x in L if abs(x["t"] - t) <= FENETRE / 2]
    return (statistics.fmean(sel), len(sel)) if sel else (None, 0)


def runs(imgs):
    out = []
    for x in imgs:
        key = (x["lock"], x["mask"])
        if key == (True, 15):
            continue
        if out and out[-1]["fin"] == x["i"] - 1 and out[-1]["key"] == key:
            out[-1]["fin"] = x["i"]
            out[-1]["t_fin"] = x["t"]
        else:
            out.append({"debut": x["i"], "fin": x["i"], "t_debut": x["t"], "t_fin": x["t"], "key": key})
    return out


def lab_states(st):
    """Somme sur les conditions de « états affichés N / vus M / propres P » (analyse/summary.txt)."""
    p = os.path.join(SEANCE, st, "analyse", "summary.txt")
    aff = vus = 0
    with open(p, encoding="utf-8") as fh:
        for line in fh:
            m = re.search(r"états affichés (\d+) / vus (\d+)", line)
            if m:
                aff += int(m.group(1))
                vus += int(m.group(2))
    return aff, vus


def pose_series(d, B, ratios=(1.0, 1.0)):
    """Bords de l'écran (bords.py), bords cachés estimés, marges des marqueurs, centre, trapèze.

    Pour chaque image lue : échelle s = celle du décodeur (image verrouillée), sinon largeur mesurée
    / 3200 (CALCUL ; contrôlé : largeur / (3200 s) = 1,000 à 1,004 et hauteur / (2000 s) = 0,99 à
    1,01 sur les images où tout est visible, controle_bords.csv). Bords haut et bas : droite par
    les deux bandes de colonnes (abscisses 25 % et 75 %) ; bords gauche et droit : droite par les
    deux bandes de rangées (30 % et 70 %). Un bord non visible est ESTIMÉ (CALCUL) par le bord
    opposé ± 2000 s × rapport (ou ± 3200 s × rapport), rapport = médiane mesurée sur la rafale
    (controle_bords.csv) ; incertitude de l'ordre de ± 0,5 % de la hauteur (± 10 px éq. 4K). Marge de l'anneau d'un marqueur : distance (pixels capteur,
    négative = hors de l'image) du bord extérieur de son anneau blanc (M pixels d'écran à
    l'intérieur du bord de l'écran) au bord de l'image, le plus petit des deux côtés, à la position
    du marqueur (centre à 5 M du coin) ; carré noir : même chose à 2 M.
    """
    W, H = d["W"], d["H"]
    sc = {x["i"]: x for x in d["imgs"]}

    def num(r, k):
        return float(r[k]) if r.get(k) else None
    out = []
    for r in B:
        i = int(r["index"])
        x = sc.get(i, {})
        ed = {"haut": [num(r, "haut_g"), num(r, "haut_d")], "bas": [num(r, "bas_g"), num(r, "bas_d")],
              "gauche": [num(r, "gauche_h"), num(r, "gauche_b")], "droite": [num(r, "droite_h"), num(r, "droite_b")]}
        ws = [ed["droite"][j] - ed["gauche"][j] for j in range(2)
              if ed["droite"][j] is not None and ed["gauche"][j] is not None]
        if x.get("lock") and x.get("scale"):
            s, src = x["scale"], "decodeur"
        elif ws:
            s, src = statistics.fmean(ws) / SCREEN_W, "largeur"
        else:
            s, src = None, ""
        srcs = {k: "mesure" for k in ed}
        for k in ed:
            if None in ed[k]:
                srcs[k] = "partiel" if ed[k] != [None, None] else "absent"
        if s is not None:
            for j in range(2):
                for a, b, span in (("haut", "bas", SCREEN_H * ratios[0]), ("gauche", "droite", SCREEN_W * ratios[1])):
                    if ed[a][j] is None and ed[b][j] is not None:
                        ed[a][j] = ed[b][j] - span * s
                        srcs[a] = "estime"
                    elif ed[b][j] is None and ed[a][j] is not None:
                        ed[b][j] = ed[a][j] + span * s
                        srcs[b] = "estime"

        def line(vals, p0, p1, at):
            a, b = vals
            if a is None and b is None:
                return None
            if a is None or b is None:
                return a if b is None else b
            return a + (b - a) * (at - p0) / (p1 - p0)
        ring, square = [None] * 4, [None] * 4
        if s is not None:
            m = MODULE * s
            xl = line(ed["gauche"], 0.3 * H, 0.7 * H, 0.5 * H)
            xr = line(ed["droite"], 0.3 * H, 0.7 * H, 0.5 * H)
            yt = line(ed["haut"], 0.25 * W, 0.75 * W, 0.5 * W)
            yb = line(ed["bas"], 0.25 * W, 0.75 * W, 0.5 * W)
            corners = (("gauche", "haut"), ("droite", "haut"), ("droite", "bas"), ("gauche", "bas"))
            for c, (hz, vt) in enumerate(corners):
                if None in (xl, xr, yt, yb):
                    continue
                mx = (xl + 5 * m) if hz == "gauche" else (xr - 5 * m)
                my = (yt + 5 * m) if vt == "haut" else (yb - 5 * m)
                ev = line(ed[vt], 0.25 * W, 0.75 * W, mx)       # bord haut ou bas à l'abscisse du marqueur
                eh = line(ed[hz], 0.3 * H, 0.7 * H, my)         # bord gauche ou droit à l'ordonnée du marqueur
                mv = ev if vt == "haut" else H - ev
                mh = eh if hz == "gauche" else W - eh
                ring[c] = min(mv, mh) + m
                square[c] = min(mv, mh) + 2 * m
        cx = cy = None
        lr = [(ed["gauche"][j] + ed["droite"][j]) / 2 for j in range(2)
              if ed["gauche"][j] is not None and ed["droite"][j] is not None]
        tb = [(ed["haut"][j] + ed["bas"][j]) / 2 for j in range(2)
              if ed["haut"][j] is not None and ed["bas"][j] is not None]
        if lr:
            cx = statistics.fmean(lr) - W / 2
        if tb:
            cy = statistics.fmean(tb) - H / 2
        wt = [ed["droite"][j] - ed["gauche"][j]
              if ed["droite"][j] is not None and ed["gauche"][j] is not None else None for j in range(2)]
        ks = wt[0] / wt[1] if None not in wt and srcs["gauche"] == srcs["droite"] == "mesure" else None
        out.append({"i": i, "t": float(r["t_s"]), "mask": x.get("mask"), "lock": bool(x.get("lock")),
                    "s": s, "s_src": src,
                    "edge": {k: (None if None in v else statistics.fmean(v)) for k, v in ed.items()},
                    "edge_src": srcs, "ring": ring, "square": square, "cx": cx, "cy": cy, "keystone": ks})
    return out


def controle_bords(d, B):
    """Contrôle des bords contre l'échelle du décodeur : hauteur / (2000 s) et largeur / (3200 s)."""
    sc = {x["i"]: x["scale"] for x in d["imgs"] if x["lock"] and x["scale"]}
    hr, wr = [], []
    for r in B:
        s = sc.get(int(r["index"]))
        if not s:
            continue
        for a, b in (("haut_g", "bas_g"), ("haut_d", "bas_d")):
            if r[a] and r[b]:
                hr.append((float(r[b]) - float(r[a])) / (SCREEN_H * s))
        for k in "hb":
            if r["droite_" + k] and r["gauche_" + k]:
                wr.append((float(r["droite_" + k]) - float(r["gauche_" + k])) / (SCREEN_W * s))
    def st(v):
        return [len(v), f(min(v)), f(statistics.median(v)), f(max(v))] if v else [0, None, None, None]
    return st(hr) + st(wr)


def main():
    global SEANCE, NEQ, BORDS, DETAIL
    argv = sys.argv[1:]
    SEANCE = opt(argv, "--seance", SEANCE)
    NEQ = opt(argv, "--neq", NEQ)
    BORDS = opt(argv, "--bords", BORDS)
    DETAIL = opt(argv, "--detail", None)
    data = [load(st) for st in ETAPES]
    t_ref = data[0]["t0"]
    order = sorted(data, key=lambda d: d["t0"])
    assert [d["st"] for d in order] == ETAPES, "ordre chronologique inattendu"
    lines = []

    # ------------------------------------------------------------------ modes.csv
    mcols = ["etape", "ordre", "debut_s_apres_cadrage", "capture", "ips", "images", "verrouillees",
             "part_verrouillee_pct", "masques", "echelle_capture_mediane", "facteur_eq4K_CALCUL",
             "echelle_eq4K_mediane", "echelle_eq4K_debut", "echelle_eq4K_fin", "derive_pct_CALCUL",
             "focus_dpt_min", "focus_dpt_max", "pose_ns", "iso", "rms_px_median",
             "thermique_fin", "marge_thermique_10s_fin", "batterie_C_fin"]
    mrows = []
    for k, d in enumerate(data):
        L = [x for x in d["imgs"] if x["lock"] and x["scale"]]
        sc = [x["scale"] for x in L]
        foc = [r.get("focus_distance") for r in d["frames"] if r.get("focus_distance") is not None]
        masks = {}
        for x in d["imgs"]:
            key = f"{x['mask']}{'' if x['lock'] else 'nv'}"
            masks[key] = masks.get(key, 0) + 1
        s0, _ = scale_at(d, 0.0)
        s1, _ = scale_at(d, None)
        th = d["status"].get("thermal", {})
        mrows.append([d["st"], k, f((d["t0"] - t_ref) / 1e9, 1), f"{d['W']}x{d['H']}", d["fps"],
                      len(d["imgs"]), len(L), f(100 * len(L) / len(d["imgs"]), 2),
                      " ".join(f"{m}:{n}" for m, n in sorted(masks.items(), key=lambda a: -a[1])),
                      f(statistics.median(sc)), f(d["k4"]), f(statistics.median(sc) * d["k4"]),
                      f(s0 * d["k4"]), f(s1 * d["k4"]), f(100 * (s1 / s0 - 1), 2),
                      f(min(foc), 4), f(max(foc), 4),
                      statistics.median(r["exposure_ns"] for r in d["frames"] if r.get("exposure_ns") is not None),
                      statistics.median(r["iso"] for r in d["frames"] if r.get("iso") is not None),
                      f(statistics.median(x["rms"] for x in L if x["rms"] is not None), 3),
                      th.get("thermal_status_name"), th.get("thermal_headroom_10s"), th.get("battery_temp_c")])
    wcsv("modes.csv", mcols, mrows)

    # ------------------------------------------------------------------ derive.csv
    drows = []
    for d in data:
        s0, _ = scale_at(d, 0.0)
        tend = [x for x in d["imgs"] if x["lock"]][-1]["t"]
        for p in POINTS:
            if p is not None and p > tend:
                continue
            s, n = scale_at(d, p)
            drows.append([d["st"], f"{d['W']}x{d['H']}@{d['fps']}", "fin" if p is None else p,
                          f(tend if p is None else p, 2), n, f(s), f(None if s is None else s * d["k4"]),
                          f(None if s is None else 100 * (s / s0 - 1), 2)])
    wcsv("derive.csv", ["etape", "mode", "point", "t_s", "images_moyennees", "echelle_capture",
                        "echelle_eq4K_CALCUL", "ecart_au_debut_pct_CALCUL"], drows)

    # ------------------------------------------------------------------ echelle_par_seconde.csv
    prows = []
    for d in data:
        L = [x for x in d["imgs"] if x["lock"] and x["scale"]]
        by = {}
        for x in L:
            by.setdefault(int(x["t"]), []).append(x["scale"])
        for s in sorted(by):
            v = statistics.fmean(by[s])
            prows.append([d["st"], s, len(by[s]), f(v), f(v * d["k4"]),
                          f((d["t0"] - t_ref) / 1e9 + s + 0.5, 1)])
    wcsv("echelle_par_seconde.csv", ["etape", "seconde", "images", "echelle_capture", "echelle_eq4K_CALCUL",
                                     "temps_seance_s_CALCUL"], prows)

    # ------------------------------------------------------------------ marqueurs.csv
    krows = []
    for d in data:
        for r in runs(d["imgs"]):
            lock, m = r["key"]
            krows.append([d["st"], f"{d['W']}x{d['H']}@{d['fps']}", r["debut"], r["fin"], r["fin"] - r["debut"] + 1,
                          f(r["t_debut"], 3), f(r["t_fin"], 3), int(lock), m,
                          mask_names(m) if lock else f"non verrouillée (masque {m} : seuls "
                          + "+".join(NOMS[i] for i in range(4) if (m >> i) & 1) + " trouvés)" if m else "non verrouillée (écran non localisé)"])
    wcsv("marqueurs.csv", ["etape", "mode", "image_debut", "image_fin", "images", "t_debut_s", "t_fin_s",
                           "verrouillee", "masque", "marqueurs_absents"], krows)

    # ------------------------------------------------------------------ synchro.csv
    srows = []
    for d in data:
        n = len(d["imgs"])
        nl = sum(1 for x in d["imgs"] if x["lock"])
        nh = sum(1 for x in d["imgs"] if any(h.strip() for h in x["hdr"]))
        nh2 = sum(1 for x in d["imgs"] if all(h.strip() for h in x["hdr"]))
        if d["ff1"]:
            aff = d["txc"].get("etats_rafale")
            seen = {h for x in d["imgs"] for h in x["hdr"] if h.strip()}
            ets = rcsv(os.path.join(SEANCE, d["st"], "decode", "rapport", "etats.csv"))
            vus = len(seen)
            source = "tx_check.json etats_rafale ; compteurs distincts lus dans images.csv"
            dec = len(ets)
        else:
            aff, vus = lab_states(d["st"])
            source = "analyse/summary.txt : somme des « états affichés / vus » des conditions"
            dec = None
        p_img = 100 * nl / n
        p_et = None if not aff else 100 * vus / aff
        ok = p_img >= 95 and p_et is not None and p_et >= 95
        srows.append([d["st"], f"{d['W']}x{d['H']}", d["fps"], n, nl, f(p_img, 2), nh, nh2, f(100 * nh / n, 2),
                      aff, vus, dec, f(p_et, 2), "oui" if ok else "non", source])
    wcsv("synchro.csv", ["etape", "capture", "ips", "images", "verrouillees", "verrou_pct", "images_bandeau_lu",
                         "images_deux_bandeaux", "bandeau_lu_pct_images", "etats_affiches_rafale", "etats_lus",
                         "etats_decodes_ff1", "etats_lus_pct", "critere_A2_95_95", "source_etats"], srows)

    # ------------------------------------------------------------------ prolonges.csv
    pcols = ["etape", "compteur", "prolonge", "incertain", "presents", "rafraichissements_est", "dans_rafale",
             "images", "blocs", "decodes", "non_convergents", "iterations_moyennes",
             "iter_moy_voisins_pm5_CALCUL", "neq_decodes", "neq_iterations_moyennes"]
    prow = []
    for d in [x for x in data if x["ff1"]]:
        ets = {int(r["compteur"]): r for r in rcsv(os.path.join(SEANCE, d["st"], "decode", "rapport", "etats.csv"))}
        neq_p = os.path.join(NEQ, d["st"] + "-neq", "rapport", "etats.csv")
        neq = {int(r["compteur"]): r for r in rcsv(neq_p)} if os.path.exists(neq_p) else {}
        lo, hi = min(ets), max(ets)
        for r in jl(os.path.join(SEANCE, d["st"], "tx_log.jsonl")):
            if r.get("type") != "state" or not (r.get("prolonged") or r.get("prolonged_uncertain")):
                continue
            c = r["counter"]
            e = ets.get(c)
            vois = [float(ets[j]["iterations_moyennes"]) for j in range(c - 5, c + 6) if j != c and j in ets]
            nq = neq.get(c)
            prow.append([d["st"], c, int(bool(r.get("prolonged"))), int(bool(r.get("prolonged_uncertain"))),
                         r.get("presents"), r.get("refreshes_est"), int(lo <= c <= hi),
                         e and e["images"], e and e["blocs"], e and e["decodes"], e and e["non_convergents"],
                         e and e["iterations_moyennes"], f(statistics.fmean(vois), 2) if vois else None,
                         nq and nq["decodes"], nq and nq["iterations_moyennes"]])
    wcsv("prolonges.csv", pcols, prow)

    # Images par état dans chaque rafale FF1 (effet attendu d'un état prolongé : une image de plus).
    ipe_rows = []
    for d in [x for x in data if x["ff1"]]:
        ets = rcsv(os.path.join(SEANCE, d["st"], "decode", "rapport", "etats.csv"))
        hist = {}
        for r in ets:
            hist[r["images"]] = hist.get(r["images"], 0) + 1
        ipe_rows.append([d["st"], " ".join(f"{k}:{v}" for k, v in sorted(hist.items(), key=lambda a: int(a[0])))])
    wcsv("images_par_etat.csv", ["etape", "histogramme_images_par_etat_decode"], ipe_rows)

    # ------------------------------------------------------------------ bords (MESURE luma.raw)
    pose_rows, marg_rows, inc_rows, sec_rows, ctl_rows = [], [], [], [], []
    for d in data:
        p = os.path.join(BORDS, f"bords_{d['st']}.csv")
        mode = f"{d['W']}x{d['H']}@{d['fps']}"
        if not os.path.exists(p):
            marg_rows.append([d["st"], mode, "NOT RUN (luma.raw du cadrage supprimé après analyse, § 3.1)"]
                             + [None] * 26)
            ctl_rows.append([d["st"], mode, "NOT RUN"] + [None] * 7)
            continue
        B = rcsv(p)
        ctl = controle_bords(d, B)
        # Bords cachés estimés avec le rapport MESURÉ de la rafale (hauteur / (2000 s), largeur /
        # (3200 s), médianes sur les images où les deux bords sont visibles ; 1 si moins de 10).
        ratios = (ctl[2] if ctl[0] >= 10 else 1.0, ctl[6] if ctl[4] >= 10 else 1.0)
        ctl_rows.append([d["st"], mode] + ctl + [ratios[0], ratios[1]])
        poses = pose_series(d, B, ratios)
        k4 = d["k4"]

        def e4(v, nd=1):
            return None if v is None else f(v * k4, nd)
        for q in poses:
            pose_rows.append([d["st"], q["i"], f(q["t"], 4), q["mask"], int(q["lock"]), f(q["s"]), q["s_src"],
                              *[f(q["edge"][k], 1) for k in ("haut", "bas", "gauche", "droite")],
                              *[q["edge_src"][k] for k in ("haut", "bas", "gauche", "droite")],
                              *[e4(q["ring"][c]) for c in range(4)], *[e4(q["square"][c]) for c in range(4)],
                              e4(q["cx"]), e4(q["cy"]), f(q["keystone"], 4)])
        row = [d["st"], mode, len(poses)]
        for c in range(4):
            v = sorted(q["ring"][c] * k4 for q in poses if q["ring"][c] is not None)
            vs = [q["square"][c] * k4 for q in poses if q["square"][c] is not None]
            if v:
                row += [f(v[0], 1), f(v[max(0, int(0.05 * len(v)) - 1)], 1), f(statistics.median(v), 1),
                        f(100 * sum(1 for x in v if x < 0) / len(v), 1),
                        f(100 * sum(1 for x in vs if x < 0) / len(vs), 1)]
            else:
                row += [None] * 5
        cxs = [q["cx"] * k4 for q in poses if q["cx"] is not None]
        cys = [q["cy"] * k4 for q in poses if q["cy"] is not None]
        ks = [q["keystone"] for q in poses if q["keystone"] is not None]
        row += [f(max(cxs) - min(cxs), 1) if cxs else None, f(max(cys) - min(cys), 1) if cys else None,
                f(min(ks), 4) if ks else None, f(max(ks), 4) if ks else None,
                f(statistics.median(cxs), 1) if cxs else None, f(statistics.median(cys), 1) if cys else None]
        marg_rows.append(row)
        for q in poses:
            if q["mask"] != 15 or not q["lock"]:
                inc_rows.append([d["st"], q["i"], f(q["t"], 3), q["mask"], int(q["lock"]), f(q["s"]), q["s_src"],
                                 *[e4(q["ring"][c]) for c in range(4)], *[e4(q["square"][c]) for c in range(4)]])
        by = {}
        for q in poses:
            by.setdefault(int(q["t"]), []).append(q)
        for sec in sorted(by):
            L = by[sec]

            def mean(key):
                v = [q[key] for q in L if q[key] is not None]
                return statistics.fmean(v) if v else None
            sec_rows.append([d["st"], sec, len(L), e4(mean("s"), 4), e4(mean("cx")), e4(mean("cy")),
                             f(mean("keystone"), 4)])
    corner_cols = []
    for c in range(4):
        n = NOMS[c]
        corner_cols += [f"anneau_{n}_min_eq4K", f"anneau_{n}_p5_eq4K", f"anneau_{n}_mediane_eq4K",
                        f"anneau_{n}_coupe_pct_images", f"carre_{n}_coupe_pct_images"]
    wcsv("marges.csv", ["etape", "mode", "images_lues"] + corner_cols +
         ["etendue_centre_x_eq4K", "etendue_centre_y_eq4K", "trapeze_min", "trapeze_max",
          "centre_x_mediane_eq4K", "centre_y_mediane_eq4K"], marg_rows)
    wcsv("controle_bords.csv", ["etape", "mode", "n_hauteur", "hauteur_sur_2000s_min", "hauteur_sur_2000s_mediane",
                                "hauteur_sur_2000s_max", "n_largeur", "largeur_sur_3200s_min",
                                "largeur_sur_3200s_mediane", "largeur_sur_3200s_max",
                                "rapport_h_utilise", "rapport_l_utilise"], ctl_rows)
    # Détail image par image (≈ 0,45 Mo) : seulement avec --detail, vers le dossier donné.
    if DETAIL:
        wcsv(os.path.join(DETAIL, "pose_images.csv"), ["etape", "image", "t_s", "masque", "verrouillee", "echelle_capture", "source_echelle",
                             "bord_haut_px", "bord_bas_px", "bord_gauche_px", "bord_droite_px",
                             "src_haut", "src_bas", "src_gauche", "src_droite"]
         + [f"anneau_{NOMS[c]}_eq4K" for c in range(4)] + [f"carre_{NOMS[c]}_eq4K" for c in range(4)]
         + ["centre_x_eq4K", "centre_y_eq4K", "trapeze_haut_sur_bas"], pose_rows)
    wcsv("pose_incidents.csv", ["etape", "image", "t_s", "masque", "verrouillee", "echelle_capture", "source_echelle"]
         + [f"anneau_{NOMS[c]}_eq4K" for c in range(4)] + [f"carre_{NOMS[c]}_eq4K" for c in range(4)], inc_rows)
    wcsv("pose_par_seconde.csv", ["etape", "seconde", "images_lues", "echelle_eq4K", "centre_x_eq4K",
                                  "centre_y_eq4K", "trapeze_haut_sur_bas"], sec_rows)

    # ------------------------------------------------------------------ transitions.csv (CALCUL)
    # Entre deux rafales successives : échelle éq. 4K à la fin de l'une et au début de l'autre,
    # mise au point de chacune ; rapport des variations relatives (échelle / mise au point).
    # Téléphone tenu à la main : un saut d'échelle entre deux rafales mêle le mouvement de la main
    # pendant la pause et un éventuel écart de champ entre modes ; on ne peut pas les séparer (M3).
    trows = []
    for a, b in zip(data[:-1], data[1:]):
        sa, _ = scale_at(a, None)
        sb, _ = scale_at(b, 0.0)
        fa = a["frames"][0].get("focus_distance")
        fb = b["frames"][0].get("focus_distance")
        ds = 100 * (sb * b["k4"] / (sa * a["k4"]) - 1)
        dfo = 100 * (fb / fa - 1)
        gap = (b["t0"] - a["t0"]) / 1e9 - a["imgs"][-1]["t"]
        trows.append([a["st"], b["st"], f"{a['W']}x{a['H']}@{a['fps']}", f"{b['W']}x{b['H']}@{b['fps']}", f(gap, 1),
                      f(sa * a["k4"]), f(sb * b["k4"]), f(ds, 2), f(fa, 4), f(fb, 4), f(dfo, 2),
                      f(ds / dfo, 2) if abs(dfo) > 0.5 else None])
    wcsv("transitions.csv", ["avant", "apres", "mode_avant", "mode_apres", "pause_s", "echelle_eq4K_fin_avant",
                             "echelle_eq4K_debut_apres", "saut_echelle_pct", "focus_dpt_avant", "focus_dpt_apres",
                             "saut_focus_pct", "rapport_sauts"], trows)
    # Transitoire de début : écart extrême de l'échelle sur [0 ; 3 s] à la médiane de [3 ; 10 s].
    xrows = []
    for d in data:
        L = [x for x in d["imgs"] if x["lock"] and x["scale"]]
        a3 = [x["scale"] for x in L if x["t"] < 3.0]
        ref = [x["scale"] for x in L if 3.0 <= x["t"] < 10.0]
        if not a3 or not ref:
            xrows.append([d["st"], f"{d['W']}x{d['H']}@{d['fps']}"] + [None] * 5)
            continue
        m = statistics.median(ref)
        xrows.append([d["st"], f"{d['W']}x{d['H']}@{d['fps']}", f(m * d["k4"]), f(max(a3) * d["k4"]),
                      f(min(a3) * d["k4"]), f(100 * (max(a3) / m - 1), 2), f(100 * (min(a3) / m - 1), 2)])
    wcsv("transitoire_debut.csv", ["etape", "mode", "mediane_3_10s_eq4K", "max_0_3s_eq4K", "min_0_3s_eq4K",
                                   "ecart_max_pct", "ecart_min_pct"], xrows)

    # ------------------------------------------------------------------ resume.txt
    with open(os.path.join(HERE, "resume.txt"), "w", encoding="utf-8", newline="\n") as fh:
        fh.write("Géométrie de la séance C0 (2026-12-05) — produit par geometrie.py ; MESURE sauf CALCUL indiqué\n")
        fh.write("Non filmées (NOT RUN) : " + ", ".join(NON_FILMEES) + "\n")
        fh.write("Téléphone TENU À LA MAIN pendant toute la séance (fait établi par l'utilisateur) : dérives "
                 "d'échelle et sauts entre rafales = mouvement de la main d'abord ; M3 (champ par mode) NON CONCLU "
                 "(voir bouge.py, champ_modes.csv).\n\n")
        for r in mrows:
            fh.write(f"{r[0]:26s} {r[3]:>9s}@{r[4]:<2d} t0 {r[2]:>7} s ; verrou {r[6]}/{r[5]} ; masques {r[8]} ; "
                     f"échelle éq. 4K médiane {r[11]} (début {r[12]}, fin {r[13]}, dérive {r[14]} %) ; "
                     f"focus {r[15]}–{r[16]} dpt ; fin : {r[20]}, {r[22]} °C\n")
    print(open(os.path.join(HERE, "resume.txt"), encoding="utf-8").read())


if __name__ == "__main__":
    main()
