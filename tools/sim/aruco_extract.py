#!/usr/bin/env python3
"""Extraction des motifs ArUco DICT_4X4_50 (IDs 0..3) depuis OpenCV.

Pourquoi ce script : le profil P0 impose les marqueurs OpenCV DICT_4X4_50. Les motifs
binaires intégrés en constantes dans `crates/phy/src/aruco.rs` ne doivent pas être recopiés
à la main ni « devinés » : ils sont produits ici par `cv2.aruco.generateImageMarker`, la
fonction même qu'utilise OpenCV pour dessiner un marqueur, puis figés dans une fixture JSON
que les tests Rust relisent.

Usage :
    python tools/sim/aruco_extract.py --write   # écrit tools/sim/fixtures/aruco_4x4_50.json
    python tools/sim/aruco_extract.py --check   # vérifie que la fixture correspond à OpenCV
    python tools/sim/aruco_extract.py --rust    # affiche les constantes Rust

Convention : 1 = cellule blanche, 0 = cellule noire, ligne-major depuis le coin haut-gauche
du marqueur dans son orientation canonique (celle de generateImageMarker).
"""
import argparse
import json
import pathlib

import cv2
import numpy as np

FIXTURE = pathlib.Path(__file__).resolve().parent / "fixtures" / "aruco_4x4_50.json"
IDS = (0, 1, 2, 3)


def extract():
    dictionary = cv2.aruco.getPredefinedDictionary(cv2.aruco.DICT_4X4_50)
    assert dictionary.markerSize == 4
    markers = []
    for marker_id in IDS:
        # 6 pixels = 4 bits + 2 * borderBits(=1) : un pixel par cellule, aucune interpolation.
        img = cv2.aruco.generateImageMarker(dictionary, marker_id, 6, borderBits=1)
        assert img.shape == (6, 6) and set(np.unique(img)) <= {0, 255}
        cells = (img // 255).astype(int)
        # La bordure (borderBits=1) doit être entièrement noire.
        assert cells[0, :].sum() == 0 and cells[5, :].sum() == 0
        assert cells[:, 0].sum() == 0 and cells[:, 5].sum() == 0
        inner = cells[1:5, 1:5]
        markers.append({
            "id": marker_id,
            "bits_white_is_1": inner.tolist(),
            "bytes_list_rot0_hex": bytes(dictionary.bytesList[marker_id, 0]).hex(),
        })
    return {
        "dictionary": "DICT_4X4_50",
        "opencv_version": cv2.__version__,
        "border_bits": 1,
        "convention": "1 = blanc, 0 = noir ; ligne-major depuis le coin haut-gauche du marqueur",
        "corner_order": "OpenCV : coin 0 haut-gauche, 1 haut-droit, 2 bas-droit, 3 bas-gauche (sens horaire, repère du marqueur)",
        "markers": markers,
    }


def rust_constants(data):
    lines = ["pub const MARKER_BITS: [[[u8; 4]; 4]; 4] = ["]
    for m in data["markers"]:
        rows = ", ".join("[" + ", ".join(str(b) for b in row) + "]" for row in m["bits_white_is_1"])
        lines.append(f"    // ID {m['id']}")
        lines.append(f"    [{rows}],")
    lines.append("];")
    return "\n".join(lines)


def main():
    p = argparse.ArgumentParser()
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--write", action="store_true")
    g.add_argument("--check", action="store_true")
    g.add_argument("--rust", action="store_true")
    args = p.parse_args()
    data = extract()
    text = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
    if args.write:
        FIXTURE.parent.mkdir(parents=True, exist_ok=True)
        FIXTURE.write_text(text, encoding="utf-8")
        print("WROTE", FIXTURE)
    elif args.check:
        on_disk = json.loads(FIXTURE.read_text(encoding="utf-8"))
        # La version d'OpenCV peut différer ; seuls les motifs comptent.
        assert on_disk["markers"] == data["markers"], "motifs ArUco différents de la fixture"
        print("PASS: motifs DICT_4X4_50 IDs 0..3 identiques à OpenCV", cv2.__version__)
    else:
        print(rust_constants(data))


if __name__ == "__main__":
    main()
