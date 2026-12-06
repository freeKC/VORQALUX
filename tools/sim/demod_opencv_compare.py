#!/usr/bin/env python3
"""Compare le détecteur ArUco de vq-phy (Rust) à cv2.aruco sur des captures simulées.

Entrée : dossier produit par
    cargo run -p vq-phy --release --example export_detect -- <dossier>
(PNG + detections.json : coins vrais issus de l'homographie du simulateur et coins VORQALUX,
convention OpenCV, centre du pixel i en i).

Sortie : pour chaque image, erreur moyenne / maximale des coins par rapport à la vérité,
pour VORQALUX et pour OpenCV (DICT_4X4_50, raffinement sous-pixel CORNER_REFINE_SUBPIX),
et écart entre les deux détecteurs.

Usage : python -P tools/sim/demod_opencv_compare.py <dossier>
(OpenCV installé dans le site-packages utilisateur : ne pas passer -I, qui l'exclut.)
"""
import json
import math
import sys
from pathlib import Path

import cv2
import numpy as np


def detect_opencv(gray):
    dictionary = cv2.aruco.getPredefinedDictionary(cv2.aruco.DICT_4X4_50)
    params = cv2.aruco.DetectorParameters()
    params.cornerRefinementMethod = cv2.aruco.CORNER_REFINE_SUBPIX
    detector = cv2.aruco.ArucoDetector(dictionary, params)
    corners, ids, _ = detector.detectMarkers(gray)
    out = {}
    if ids is None:
        return out
    for c, i in zip(corners, ids.flatten()):
        if int(i) < 4:
            out[str(int(i))] = c.reshape(4, 2).tolist()
    return out


def errors(found, truth):
    errs = []
    for mid, pts in found.items():
        if mid not in truth:
            continue
        for p, q in zip(pts, truth[mid]):
            errs.append(math.hypot(p[0] - q[0], p[1] - q[1]))
    return errs


def fmt(errs, n_markers):
    if not errs:
        return f"{n_markers}/4 marqueurs, —"
    return f"{n_markers}/4 marqueurs, moy {np.mean(errs):.3f} px, max {np.max(errs):.3f} px"


def main():
    # La console Windows (cp1252) ne sait pas afficher tous les caractères du rapport.
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    root = Path(sys.argv[1])
    data = json.loads((root / "detections.json").read_text(encoding="utf-8"))
    print(f"OpenCV {cv2.__version__}")
    for img in data["images"]:
        gray = cv2.imread(str(root / img["file"]), cv2.IMREAD_GRAYSCALE)
        cv = detect_opencv(gray)
        vq = img["vorqalux"]
        truth = img["truth"]
        cross = []
        for mid in set(cv) & set(vq):
            for p, q in zip(cv[mid], vq[mid]):
                cross.append(math.hypot(p[0] - q[0], p[1] - q[1]))
        print(f"{img['file']:<24} VORQALUX : {fmt(errors(vq, truth), len(vq))} | "
              f"OpenCV : {fmt(errors(cv, truth), len(cv))} | "
              f"écart VQ↔CV moy {np.mean(cross) if cross else float('nan'):.3f} px")
    return 0


if __name__ == "__main__":
    sys.exit(main())
