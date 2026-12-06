#!/usr/bin/env python3
"""Mouvement de la main pendant les rafales de la séance C0, pertes par état, sortie des marqueurs.

Usage : python -I -X utf8 bouge.py [--seance D:/dev/VORQALUX/work/lab/seanceC0-20261205]

FAIT ÉTABLI (utilisateur, après la séance) : le téléphone était TENU À LA MAIN pendant toute la
séance, sans support. Tout ce qui suit mesure donc des conditions d'usage à la main (décodage hors
ligne). Réutilise geometrie.py (même dossier : chargement des rafales, bords de l'écran estimés).

Entrées (LECTURE SEULE) : les mêmes que geometrie.py, plus <étape>/decode/rapport/etats.csv et
images.csv (colonnes etats_attribues, rangees_propres) des rafales FF1, et bords/bords_<étape>.csv
(MESURE de bords.py sur les luma.raw des copies vérifiées de E:).

Écrit dans le dossier du script :
  bouge.csv          par rafale : amplitude et vitesse du bougé (échelle, centre, rotation),
                     flou de bougé à la pose de 8 ms, résidu de recalage ;
  pertes_etats.csv   par rafale FF1 et par classe d'états : états, blocs, blocs perdus ;
  etats_perdus.csv   chaque état FF1 qui perd au moins un bloc (ou jamais décodé), avec ses images ;
  incident.csv       F-r6 images 0 à 30 et 300 à 360, F-t3 images 0 à 30 : une ligne par image lue ;
  seuil_marqueurs.csv marge du carré noir au bord de l'image, marqueurs trouvés contre perdus ;
  echelle_admise.csv CALCUL : plus grande échelle médiane qui aurait gardé les quatre carrés noirs
                     dans le champ pendant toute la rafale (même trajectoire de la main, distance
                     multipliée par 1 / k), pour plusieurs marges exigées ;
  champ_modes.csv    M3 : échelle par rafale et par mode, mise au point ; NON CONCLU (main) ;
  regles.csv         chiffres des règles de procédure proposées : usage à la main (fenêtre d'échelle)
                     et amplitude du bougé à la main (lignes « bouge_main ») ; la proposition d'un
                     support fixe n'est PAS retenue (décision de l'utilisateur, STATUS.md, 19 h 45 :
                     toujours à la main).

Unités : « éq. 4K » = pixels d'une image 3840 × 2160 (pixels capteur × 3840 / largeur de capture,
CALCUL ; tous les modes filmés sont en 16:9 ; cette conversion ne présume PAS que les modes ont le
même champ : chaque position est relative à l'image de son propre mode).
Natures : MESURE (capture physique analysée telle quelle), CALCUL (différences, rapports, vitesses),
HYPOTHÈSE (indiquée en clair).
"""
import csv
import math
import os
import statistics
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True   # pas de __pycache__ dans le dépôt
import geometrie as G  # noqa: E402

POSE_S = 0.008          # pose des captures (frames.jsonl : exposure_ns = 8 000 000 partout, modes.csv)
CELL = 2                # c = 2 px d'écran (FF1, summary.txt de F-r6 et F-t3)
MARGES_EXIGEES = (0, 10, 20, 40)   # px éq. 4K : marge exigée du carré noir au bord de l'image


def pct(v, q):
    v = sorted(v)
    if not v:
        return None
    return v[min(len(v) - 1, max(0, int(round(q * (len(v) - 1)))))]


def rot_deg(r, W, H):
    """Rotation de l'écran dans l'image (degrés, sens horaire à l'écran, y vers le bas), MESURE.

    Moyenne des pentes des bords haut et bas (bandes à 25 % et 75 % de la largeur) et, au signe
    près, des bords gauche et droit (bandes à 30 % et 70 % de la hauteur) ; un couple de bords
    opposés n'est pris que s'il est complet, ce qui annule le trapèze (perspective)."""
    def g(k):
        return float(r[k]) if r.get(k) else None
    out = []
    a = [g("haut_g"), g("haut_d"), g("bas_g"), g("bas_d")]
    if None not in a:
        out.append(math.degrees(math.atan(((a[1] - a[0]) + (a[3] - a[2])) / 2 / (0.5 * W))))
    b = [g("gauche_h"), g("gauche_b"), g("droite_h"), g("droite_b")]
    if None not in b:
        out.append(-math.degrees(math.atan(((b[1] - b[0]) + (b[3] - b[2])) / 2 / (0.4 * H))))
    return statistics.fmean(out) if out else None


def main():
    argv = sys.argv[1:]
    G.SEANCE = G.opt(argv, "--seance", G.SEANCE)
    data = [G.load(st) for st in G.ETAPES]
    brows, prow, lrows, irows, srows, arows = [], [], [], [], [], []

    for d in data:
        st, W, H, k4 = d["st"], d["W"], d["H"], d["k4"]
        mode = f"{W}x{H}@{d['fps']}"
        imgs = d["imgs"]
        L = [x for x in imgs if x["lock"] and x["scale"]]
        sc_by_i = {x["i"]: x for x in imgs}
        # ---- échelle : amplitude et vitesse d'une image à la suivante (décodeur, toutes images)
        ds = []
        for a, b in zip(imgs[:-1], imgs[1:]):
            if a["lock"] and b["lock"] and a["scale"] and b["scale"] and b["i"] == a["i"] + 1:
                ds.append(100 * abs(b["scale"] / a["scale"] - 1) * d["fps"])   # %/s
        scales = [x["scale"] * k4 for x in L]
        sec = {}
        for x in L:
            sec.setdefault(int(x["t"]), []).append(x["scale"] * k4)
        smean = [statistics.fmean(v) for v in sec.values()]
        rms = [x["rms"] for x in L if x["rms"] is not None]
        # ---- bords : centre, rotation, marges (absent pour le cadrage : luma.raw supprimé)
        p = os.path.join(G.BORDS, f"bords_{st}.csv")
        row = [st, mode, len(imgs), len(L), G.f(min(scales)), G.f(max(scales)),
               G.f(100 * (max(scales) / min(scales) - 1), 2),
               G.f(100 * (max(smean) / min(smean) - 1), 2) if smean else None,
               G.f(pct(ds, 0.5), 2), G.f(pct(ds, 0.95), 2), G.f(max(ds), 2) if ds else None,
               G.f(statistics.median(rms), 3) if rms else None, G.f(pct(rms, 0.95), 3), G.f(max(rms), 3) if rms else None]
        if not os.path.exists(p):
            brows.append(row + ["NOT RUN (luma.raw du cadrage supprimé après analyse)"] + [None] * 17)
            continue
        B = G.rcsv(p)
        ctl = G.controle_bords(d, B)
        ratios = (ctl[2] if ctl[0] >= 10 else 1.0, ctl[6] if ctl[4] >= 10 else 1.0)
        poses = G.pose_series(d, B, ratios)
        rawB = {int(r["index"]): r for r in B}
        for q in poses:
            q["rot"] = rot_deg(rawB[q["i"]], W, H)
        cx = [q["cx"] * k4 for q in poses if q["cx"] is not None]
        cy = [q["cy"] * k4 for q in poses if q["cy"] is not None]
        rots = [q["rot"] for q in poses if q["rot"] is not None]
        # vitesses entre images lues successives (pas de lecture : 1, 2, 3 ou 6 images)
        vel, vrot, steps = [], [], set()
        for a, b in zip(poses[:-1], poses[1:]):
            di = b["i"] - a["i"]
            if di > 3 or a["cx"] is None or b["cx"] is None or a["cy"] is None or b["cy"] is None:
                continue
            steps.add(di)
            dt = di / d["fps"]
            v_cap = math.hypot(b["cx"] - a["cx"], b["cy"] - a["cy"]) / dt        # px capteur / s
            s_cap = b["s"] if b["s"] else a["s"]
            vel.append((v_cap * k4, v_cap * POSE_S / (CELL * s_cap) if s_cap else None, b["i"]))
            if a["rot"] is not None and b["rot"] is not None:
                vrot.append(abs(b["rot"] - a["rot"]) / dt)
        v = [x[0] for x in vel]
        blur = [x[1] for x in vel if x[1] is not None]
        row += ["mesure", ",".join(str(s) for s in sorted(steps)), len(poses),
                G.f(max(cx) - min(cx), 1), G.f(max(cy) - min(cy), 1),
                G.f(pct(cx, 0.05), 1), G.f(pct(cx, 0.95), 1), G.f(pct(cy, 0.05), 1), G.f(pct(cy, 0.95), 1),
                G.f(min(rots), 3) if rots else None, G.f(max(rots), 3) if rots else None,
                G.f(pct(v, 0.5), 1), G.f(pct(v, 0.95), 1), G.f(max(v), 1) if v else None,
                G.f(max(blur), 3) if blur else None,
                G.f(pct(vrot, 0.95), 3), G.f(max(vrot), 3) if vrot else None]
        brows.append(row)

        # ---- seuil des marqueurs : marge du carré noir (px éq. 4K), trouvés contre perdus
        # Masque 0 (« écran non localisé ») exclu : on ne sait pas quel marqueur manque.
        for c in range(4):
            vside = "haut" if c in (0, 1) else "bas"
            found = [q["square"][c] * k4 for q in poses if q["square"][c] is not None and q["mask"]
                     and (q["mask"] >> c) & 1]
            lostq = [q for q in poses if q["square"][c] is not None and q["mask"] and not (q["mask"] >> c) & 1]
            lost = [q["square"][c] * k4 for q in lostq]
            srows.append([st, mode, G.NOMS[c], len(found), len(lost),
                          G.f(min(found), 1) if found else None, G.f(max(lost), 1) if lost else None,
                          G.f(min(found) / k4, 1) if found else None, G.f(max(lost) / k4, 1) if lost else None,
                          sum(1 for x in found if x < 0), sum(1 for x in lost if x >= 20),
                          sum(1 for q in lostq if q["edge_src"][vside] != "mesure"),
                          sum(1 for q in poses if q["mask"] == 0)])

        # ---- échelle admise (CALCUL) : trajectoire de la main gardée, distance multipliée par 1/k.
        # Positions relatives au centre de l'image ; la mise à l'échelle autour du centre de l'image
        # (sténopé, axe optique au centre : HYPOTHÈSE) multiplie toutes les distances au centre par k.
        # Pour chaque image et chaque coin : D_v = H/2 - marge verticale du carré, D_h = W/2 - marge
        # horizontale ; il faut k * D <= demi-taille - marge exigée.
        need = {m: [] for m in MARGES_EXIGEES}
        for q in poses:
            if q["s"] is None or None in (q["edge"]["haut"], q["edge"]["bas"], q["edge"]["gauche"], q["edge"]["droite"]):
                continue
            ed = q["edge"]
            m2 = 2 * G.MODULE * q["s"]
            dv = max(H / 2 - (ed["haut"] + m2), (ed["bas"] - m2) - H / 2)   # px capteur, côté le plus loin
            dh = max(W / 2 - (ed["gauche"] + m2), (ed["droite"] - m2) - W / 2)
            for m in MARGES_EXIGEES:
                need[m].append(min((H / 2 - m / k4) / dv, (W / 2 - m / k4) / dh))
        smed = statistics.median(x["scale"] for x in L) * k4
        s0 = G.scale_at(d, 0.0)[0] * k4
        ar = [st, mode, G.f(smed), G.f(s0)]
        for m in MARGES_EXIGEES:
            k = min(need[m]) if need[m] else None
            ar += [G.f(k), G.f(None if k is None else k * smed), G.f(None if k is None else k * s0)]
        arows.append(ar)

        # ---- incident : chaque image lue des plages détaillées
        if st in ("F-r6", "F-t3"):
            ets = {r["compteur"]: r for r in G.rcsv(os.path.join(G.SEANCE, st, "decode", "rapport", "etats.csv"))}
            imcsv = {int(r["index"]): r for r in G.rcsv(os.path.join(G.SEANCE, st, "decode", "rapport", "images.csv"))}
            plages = [(0, 30), (300, 360)] if st == "F-r6" else [(0, 30)]
            for q in poses:
                if not any(a <= q["i"] <= b for a, b in plages):
                    continue
                r = imcsv[q["i"]]
                e = ets.get(r["etats_attribues"])
                raw = rawB[q["i"]]
                bot = [float(raw[k]) for k in ("bas_g", "bas_d") if raw[k]]
                top = [float(raw[k]) for k in ("haut_g", "haut_d") if raw[k]]
                irows.append([st, q["i"], G.f(q["t"], 3), q["mask"], int(q["lock"]), r["echelle"] or None,
                              r["rangees_propres"], r["etats_attribues"] or None,
                              e["decodes"] if e else None, e["blocs"] if e else None,
                              G.f(min(top), 1) if top else None, G.f(H - max(bot), 1) if bot else None,
                              G.f(q["edge"]["haut"], 1), G.f(H - q["edge"]["bas"], 1) if q["edge"]["bas"] is not None else None,
                              q["edge_src"]["haut"], q["edge_src"]["bas"],
                              *[G.f(None if q["square"][c] is None else q["square"][c] * k4, 1) for c in range(4)],
                              G.f(q["rot"], 3), G.f(q["keystone"], 4)])

        # ---- pertes par état (FF1) et mouvement
        if d["ff1"]:
            ets = G.rcsv(os.path.join(G.SEANCE, st, "decode", "rapport", "etats.csv"))
            imcsv = G.rcsv(os.path.join(G.SEANCE, st, "decode", "rapport", "images.csv"))
            by_state = {}
            for r in imcsv:
                if r["etats_attribues"]:
                    by_state.setdefault(int(r["etats_attribues"]), []).append(r)
            nbl = int(ets[0]["blocs"])
            cmin = min(int(r["compteur"]) for r in ets)
            cmax = max(int(r["compteur"]) for r in ets)
            E = {int(r["compteur"]): r for r in ets}
            # vitesse du centre la plus proche (paire de lectures encadrant l'image, pas ≤ 3)
            vnear = {}
            for vv, bl, ib in vel:
                for j in range(ib - 3, ib + 1):
                    vnear[j] = max(vnear.get(j, 0.0), vv)
            # vitesse d'échelle (%/s) par image
            dsi = {}
            for a, b in zip(imgs[:-1], imgs[1:]):
                if a["lock"] and b["lock"] and a["scale"] and b["scale"] and b["i"] == a["i"] + 1:
                    dsi[b["i"]] = 100 * abs(b["scale"] / a["scale"] - 1) * d["fps"]
            classes = {}
            # images non verrouillées entre deux états : comptées à part
            unlocked = [int(r["index"]) for r in imcsv if r["verrouillee"] != "1"]
            for c in range(cmin, cmax + 1):
                rows = by_state.get(c, [])
                e = E.get(c)
                lost = nbl - int(e["decodes"]) if e else nbl
                masks = [int(r["marqueurs"] or 0) for r in rows]
                if not e:
                    cls = "jamais décodé (aucune image verrouillée attribuée)"
                elif any(m == 15 for m in masks) and all(m == 15 for m in masks):
                    cls = "toutes images à 4 marqueurs"
                elif any(m == 15 for m in masks):
                    cls = "mixte : une image à 4 marqueurs, une à 3"
                else:
                    cls = "images à 3 marqueurs seulement"
                ch = classes.setdefault(cls, [0, 0, 0, 0])
                ch[0] += 1
                ch[1] += nbl
                ch[2] += lost
                ch[3] += 1 if lost == nbl else 0
                idx = [int(r["index"]) for r in rows]
                if lost:
                    lrows.append([st, c, c - cmin, cls, len(rows), " ".join(map(str, idx)),
                                  " ".join(map(str, masks)), " ".join(r["rangees_propres"] for r in rows),
                                  " ".join(r["echelle"] for r in rows), nbl, lost,
                                  G.f(max((dsi.get(i, 0.0) for i in idx), default=None), 2) if idx else None,
                                  G.f(max((vnear[i] for i in idx if i in vnear), default=None), 1) if idx else None])
            # pertes des états « toutes images à 4 marqueurs » selon la vitesse d'échelle et du centre
            for cls, (n, bl, lo, tot) in sorted(classes.items()):
                prow.append([st, mode, cls, n, bl, lo, G.f(100 * lo / bl, 3) if bl else None, tot])
            q4 = [c for c in range(cmin, cmax + 1) if c in E and by_state.get(c)
                  and all(int(r["marqueurs"] or 0) == 15 for r in by_state[c])]
            for lo_v, hi_v in ((0, 2), (2, 5), (5, 10), (10, 1e9)):
                sel = [c for c in q4 if lo_v <= max(dsi.get(int(r["index"]), 0.0) for r in by_state[c]) < hi_v]
                bl = nbl * len(sel)
                lo = sum(nbl - int(E[c]["decodes"]) for c in sel)
                prow.append([st, mode, f"4 marqueurs, vitesse d'échelle max {lo_v}–{'∞' if hi_v > 1e8 else hi_v} %/s",
                             len(sel), bl, lo, G.f(100 * lo / bl, 3) if bl else None,
                             sum(1 for c in sel if int(E[c]["decodes"]) == 0)])
            for lo_v, hi_v in ((0, 100), (100, 200), (200, 400), (400, 1e9)):
                sel = [c for c in q4 if any(int(r["index"]) in vnear for r in by_state[c])
                       and lo_v <= max(vnear.get(int(r["index"]), 0.0) for r in by_state[c]) < hi_v]
                bl = nbl * len(sel)
                lo = sum(nbl - int(E[c]["decodes"]) for c in sel)
                prow.append([st, mode, f"4 marqueurs, vitesse du centre {lo_v}–{'∞' if hi_v > 1e8 else hi_v} px éq. 4K/s"
                             " (images lues par bords.py seulement)",
                             len(sel), bl, lo, G.f(100 * lo / bl, 3) if bl else None,
                             sum(1 for c in sel if int(E[c]["decodes"]) == 0)])
            prow.append([st, mode, f"images non verrouillées (hors états) : {len(unlocked)}"
                         + (f", indices {unlocked[0]}–{unlocked[-1]}" if unlocked else ""), None, None, None, None, None])

    G.wcsv("bouge.csv", ["etape", "mode", "images", "verrouillees", "echelle_eq4K_min", "echelle_eq4K_max",
                         "etendue_echelle_pct_CALCUL", "etendue_echelle_moy_par_seconde_pct_CALCUL",
                         "vitesse_echelle_mediane_pct_s", "vitesse_echelle_p95_pct_s", "vitesse_echelle_max_pct_s",
                         "rms_recalage_mediane_px", "rms_recalage_p95_px", "rms_recalage_max_px",
                         "bords", "pas_de_lecture_images", "images_lues",
                         "etendue_centre_x_eq4K", "etendue_centre_y_eq4K", "centre_x_p5_eq4K", "centre_x_p95_eq4K",
                         "centre_y_p5_eq4K", "centre_y_p95_eq4K", "rotation_min_deg", "rotation_max_deg",
                         "vitesse_centre_mediane_eq4K_s", "vitesse_centre_p95_eq4K_s", "vitesse_centre_max_eq4K_s",
                         "flou_bouge_max_cellules_a_8ms_CALCUL", "vitesse_rotation_p95_deg_s",
                         "vitesse_rotation_max_deg_s"], brows)
    G.wcsv("pertes_etats.csv", ["etape", "mode", "classe", "etats", "blocs", "blocs_perdus", "pertes_pct",
                                "etats_entierement_perdus"], prow)
    G.wcsv("etats_perdus.csv", ["etape", "compteur", "rang_etat", "classe", "images", "indices_images",
                                "masques", "rangees_propres", "echelles", "blocs", "blocs_perdus",
                                "vitesse_echelle_max_pct_s", "vitesse_centre_max_eq4K_s"], lrows)
    G.wcsv("incident.csv", ["etape", "image", "t_s", "masque", "verrouillee", "echelle_decodeur",
                            "rangees_propres", "etat", "etat_blocs_decodes", "etat_blocs",
                            "bord_haut_mesure_px_capteur", "marge_bas_mesuree_px_capteur", "bord_haut_px_capteur_mesure_ou_estime",
                            "marge_bas_px_capteur_mesuree_ou_estimee",
                            "src_haut", "src_bas"] + [f"carre_{G.NOMS[c]}_eq4K" for c in range(4)]
           + ["rotation_deg", "trapeze_haut_sur_bas"], irows)
    G.wcsv("seuil_marqueurs.csv", ["etape", "mode", "marqueur", "images_trouve", "images_perdu",
                                   "marge_carre_min_trouve_eq4K", "marge_carre_max_perdu_eq4K",
                                   "marge_carre_min_trouve_px_capteur", "marge_carre_max_perdu_px_capteur",
                                   "trouves_a_marge_negative", "perdus_a_marge_20_ou_plus",
                                   "perdus_bord_vertical_estime", "images_non_localisees_exclues"], srows)
    cols = ["etape", "mode", "echelle_eq4K_mediane", "echelle_eq4K_debut"]
    for m in MARGES_EXIGEES:
        cols += [f"k_max_marge{m}", f"echelle_mediane_admise_marge{m}", f"echelle_debut_admise_marge{m}"]
    G.wcsv("echelle_admise.csv", cols, arows)

    # ---- M3 (champ par mode) : échelle par rafale et par mode, mise au point de début (MESURE),
    # rapport échelle / mise au point (CALCUL ; focus_distance en dioptries, calibration du HAL non
    # vérifiée : HYPOTHÈSE qu'il suive la distance). La distance change d'une rafale à l'autre
    # (téléphone tenu à la main) : aucune conclusion sur le champ des modes n'est tirée ici.
    crows = []
    for d in data:
        L = [x for x in d["imgs"] if x["lock"] and x["scale"]]
        smed = statistics.median(x["scale"] for x in L) * d["k4"]
        s0 = G.scale_at(d, 0.0)[0] * d["k4"]
        foc = d["frames"][0].get("focus_distance")
        crows.append([d["st"], f"{d['W']}x{d['H']}@{d['fps']}", G.f(s0), G.f(smed),
                      G.f(min(x["scale"] for x in L) * d["k4"]), G.f(max(x["scale"] for x in L) * d["k4"]),
                      G.f(foc), G.f(s0 / foc) if foc else None])
    modes = {}
    for r in crows:
        modes.setdefault(r[1].split("@")[0], []).append(r)
    for m, rs in modes.items():
        crows.append([f"MODE {m}", f"{len(rs)} rafale(s)", None, f"{min(r[3] for r in rs)}–{max(r[3] for r in rs)}",
                      min(r[4] for r in rs), max(r[5] for r in rs), None, None])
    G.wcsv("champ_modes.csv", ["etape", "mode", "echelle_eq4K_debut", "echelle_eq4K_mediane", "echelle_eq4K_min",
                               "echelle_eq4K_max", "focus_dpt", "echelle_debut_sur_focus_CALCUL"], crows)

    # ---- chiffres des deux règles proposées (CALCUL sur echelle_admise.csv et bouge.csv)
    s_cad = statistics.median(x["scale"] for x in data[0]["imgs"] if x["lock"] and x["scale"]) * data[0]["k4"]
    rrows = []
    for j, m in enumerate(MARGES_EXIGEES):
        ks = [(r[4 + 3 * j], r[0]) for r in arows if r[4 + 3 * j] is not None]
        kd = [(r[6 + 3 * j], r[0]) for r in arows if r[6 + 3 * j] is not None]
        kmin, who = min(ks)
        dmin, dwho = min(kd)
        rrows.append(["main", f"marge du carré noir exigée {m} px éq. 4K", G.f(kmin), who, G.f(s_cad),
                      G.f(kmin * s_cad), G.f(dmin), dwho])
    hb = [r for r in brows if r[14] == "mesure"]
    e = min(hb, key=lambda r: r[7])
    rrows.append(["bouge_main", "plus petite étendue d'échelle (moyennes par seconde) d'une rafale à la main, %",
                  e[7], e[0], None, None, None, None])
    e = max(hb, key=lambda r: r[7])
    rrows.append(["bouge_main", "plus grande étendue d'échelle (moyennes par seconde) d'une rafale à la main, %",
                  e[7], e[0], None, None, None, None])
    e = min(hb, key=lambda r: max(r[17], r[18]))
    rrows.append(["bouge_main", "plus petite étendue du centre (max de x, y) d'une rafale à la main, px éq. 4K",
                  max(e[17], e[18]), e[0], None, None, None, None])
    G.wcsv("regles.csv", ["regle", "grandeur", "valeur", "rafale_limitante", "echelle_cadrage_eq4K",
                          "echelle_cadrage_admise_CALCUL", "echelle_debut_rafale_admise_min", "rafale_limitante_debut"],
           rrows)

    for name in ("bouge.csv", "pertes_etats.csv", "seuil_marqueurs.csv", "echelle_admise.csv",
                 "champ_modes.csv", "regles.csv"):
        print("==", name)
        print(open(os.path.join(HERE, name), encoding="utf-8").read())


if __name__ == "__main__":
    main()
