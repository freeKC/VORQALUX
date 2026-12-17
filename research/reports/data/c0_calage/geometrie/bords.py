#!/usr/bin/env python3
"""Bords de l'écran dans l'image, lus sur le luma.raw d'une capture (Python pur, sans numpy).

Usage : python -I -X utf8 bords.py <jeu de capture> <sortie.csv> [--pas N] [--plages a-b,c-d]

Nature : MESURE (capture physique analysée telle quelle ; aucune image n'est écrite).

Pour chaque image retenue (une sur N, plus toutes celles des plages données), le profil moyen de
luminance est calculé :
  - par rangée, sur deux bandes de colonnes (15 à 35 % et 65 à 85 % de la largeur : hors des
    marqueurs, qui occupent les 10 M premiers pixels d'écran de chaque coin) -> bords HAUT et BAS ;
  - par colonne, sur deux bandes de rangées (20 à 40 % et 60 à 80 % de la hauteur) -> bords GAUCHE
    et DROIT.
Le bord est le plus fort saut « extérieur sombre -> écran » dans le quart extérieur de l'image
(différence centrée sur ±k pixels, k = 3 en 3840 de large, au prorata ailleurs), affiné au demi-niveau
entre l'extérieur et l'intérieur. Il est déclaré NON VISIBLE (champ vide) si le niveau extérieur
(moyenne des 2 k premiers pixels depuis le bord de l'image) dépasse 33 % du niveau intérieur
(médiane du profil entre 40 et 100 % du quart extérieur), ou si l'écart est inférieur à 25 codes :
c'est le cas quand l'écran touche ou déborde l'image de ce côté (vérifié à l'œil sur F-r6, images
0 et 330, en cartes ASCII hors dépôt : en-tête visible dès la rangée 0 à l'image 0).

Le bord de l'écran est le bord de la bande extérieure de la trame (M = 20 pixels d'écran, gris
moyen) ; l'anneau blanc des marqueurs commence à M, leur carré noir à 2 M (crates/fast/src/layout.rs).

Colonnes : index, t_s (temps capteur depuis la première image), puis pour chaque bord et bande
la position en pixels capteur (bord haut : rangée ; bas : rangée ; gauche, droite : colonne),
niveaux extérieur et intérieur du saut, et focus_distance de frames.jsonl.
"""
import json
import os
import sys


def frames_meta(cap):
    rows = []
    with open(os.path.join(cap, "frames.jsonl"), encoding="utf-8") as fh:
        for line in fh:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    return rows


def edge(prof, outer_first, k, n_outer):
    """prof : profil complet ; outer_first : True si l'extérieur est au début (haut, gauche).

    Retourne (position, niveau extérieur, niveau intérieur) ou (None, ext, int)."""
    n = len(prof)
    # Parcours depuis l'extérieur : seq[j] = profil à j pixels du bord de l'image.
    seq = prof[:n_outer] if outer_first else prof[n - n_outer:][::-1]
    ext = sum(seq[:2 * k]) / (2 * k)                       # niveau au bord même de l'image
    inner = sorted(seq[int(0.4 * n_outer):])
    inn = inner[len(inner) // 2]                           # niveau typique de l'écran (médiane)
    if ext > 0.33 * inn or inn - ext < 25:
        return None, round(ext, 1), round(inn, 1)          # l'écran touche ou déborde ce bord
    half = (ext + inn) / 2
    pos = None
    for j in range(len(seq) - 1):
        if seq[j] < half <= seq[j + 1]:
            pos = j + (half - seq[j]) / (seq[j + 1] - seq[j]) + 0.5   # en pixels depuis le bord de l'image
            break
    if pos is None:
        return None, round(ext, 1), round(inn, 1)
    if not outer_first:
        pos = n - pos                                      # coordonnée image (rangée ou colonne)
    return round(pos, 2), round(ext, 1), round(inn, 1)


def main():
    argv = sys.argv[1:]
    pas, plages = 3, []
    if "--pas" in argv:
        i = argv.index("--pas"); pas = int(argv[i + 1]); del argv[i:i + 2]
    if "--plages" in argv:
        i = argv.index("--plages")
        for p in argv[i + 1].split(","):
            a, b = p.split("-"); plages.append((int(a), int(b)))
        del argv[i:i + 2]
    cap, out = argv
    meta = json.load(open(os.path.join(cap, "meta.json"), encoding="utf-8"))
    W, H, n = meta["width"], meta["height"], meta["frame_count"]
    raw = os.path.join(cap, "luma.raw")
    size = os.path.getsize(raw)
    if size != W * H * n:
        sys.exit(f"luma.raw : {size} octets, attendu {W * H * n} (meta.json) : copie incomplète")
    fm = frames_meta(cap)
    t0 = fm[0]["sensor_timestamp_ns"]
    keep = sorted({i for i in range(0, n, pas)} | {i for a, b in plages for i in range(a, min(b, n - 1) + 1)} | {n - 1})
    k = max(1, round(3 * W / 3840))
    nout_v, nout_h = H // 4, W // 4
    cb = [(int(0.15 * W), int(0.35 * W)), (int(0.65 * W), int(0.85 * W))]
    rb = [(int(0.20 * H), int(0.40 * H)), (int(0.60 * H), int(0.80 * H))]
    cstep = 2 if W >= 2560 else 1
    rstep = 4 if H >= 1440 else 2
    cols = ["index", "t_s", "focus_dpt"]
    for side in ("haut", "bas"):
        for j in ("g", "d"):
            cols += [f"{side}_{j}", f"{side}_{j}_ext", f"{side}_{j}_int"]
    for side in ("gauche", "droite"):
        for j in ("h", "b"):
            cols += [f"{side}_{j}", f"{side}_{j}_ext", f"{side}_{j}_int"]
    with open(raw, "rb") as fr, open(out, "w", encoding="utf-8", newline="\n") as fo:
        fo.write("# bords.py : " + cap.replace("\\", "/") + f" ({W}x{H}, {n} images, une sur {pas}"
                 + (", plages " + ",".join(f"{a}-{b}" for a, b in plages) if plages else "") + ") ; MESURE\n")
        fo.write(",".join(cols) + "\n")
        for i in keep:
            off = fm[i].get("luma_offset", i * W * H)
            fr.seek(off)
            b = fr.read(W * H)
            if len(b) != W * H:
                break
            row = [str(i), f"{(fm[i]['sensor_timestamp_ns'] - t0) / 1e9:.4f}", str(fm[i].get("focus_distance"))]
            # Rangées : profils sur les deux bandes de colonnes, quarts extérieurs seulement.
            for side, first in (("haut", True), ("bas", False)):
                for (x0, x1) in cb:
                    nb = len(range(x0, x1, cstep))
                    prof = [0.0] * H
                    ys = list(range(0, nout_v + 8 * k)) if first else list(range(H - nout_v - 8 * k, H))
                    for y in ys:
                        base = y * W
                        prof[y] = sum(b[base + x0: base + x1: cstep]) / nb
                    p, e, inn = edge(prof, first, k, nout_v)
                    row += ["" if p is None else f"{p:.2f}", "" if e is None else str(e), "" if inn is None else str(inn)]
            for side, first in (("gauche", True), ("droite", False)):
                for (y0, y1) in rb:
                    nb = len(range(y0, y1, rstep))
                    prof = [0.0] * W
                    xs = list(range(0, nout_h + 8 * k)) if first else list(range(W - nout_h - 8 * k, W))
                    for x in xs:
                        prof[x] = sum(b[y0 * W + x: y1 * W: rstep * W]) / nb
                    p, e, inn = edge(prof, first, k, nout_h)
                    row += ["" if p is None else f"{p:.2f}", "" if e is None else str(e), "" if inn is None else str(inn)]
            fo.write(",".join(row) + "\n")
            fo.flush()


if __name__ == "__main__":
    main()
