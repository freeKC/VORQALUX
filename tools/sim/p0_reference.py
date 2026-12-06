#!/usr/bin/env python3
"""Oracle indépendant du canvas P0 v1 (DOSSIER.md §4.1 et §4.2).

Ce script est écrit à partir de la SPÉCIFICATION, pas du code Rust : un désaccord entre les
deux implémentations révèle une erreur d'interprétation de l'une ou de l'autre. Il :

1. construit un état de test déterministe (18 tuiles x 4 voies, mots de 96 octets dérivés
   de SHA-256, certaines voies inactives) ;
2. rend le canvas P0 416x224 en millièmes de luminance linéaire entiers (NumPy) ;
3. convertit en sRGB 8 bits (formule IEC 61966-2-1, arrondi floor(x*255+0.5)) ;
4. place l'image à l'échelle x4 au plus proche voisin au centre d'un écran 1920x1080 gris 0,5 ;
5. vérifie avec cv2.aruco.ArucoDetector que les 4 marqueurs sont détectés avec les bons IDs
   et les bons coins ;
6. écrit (--write) ou vérifie (--check) tools/sim/fixtures/p0_canvas.json.

Choix d'interprétation (documentés aussi côté Rust, crates/phy/src/profile.rs) :
- parité du damier de l'anneau interne : coordonnées GLOBALES de macro-cellule (x+y) ;
  pair -> 0,25, impair -> 0,75 (les origines de tuiles étant paires, la parité locale est
  identique) ;
- marqueurs : noir = 0,0 et blanc = 1,0 en lumière linéaire ;
- voie B inactive : B = 0,5 ; voie de détail inactive : coefficient 0 ; une voie inactive
  l'est aussi sur ses 16 pilotes.
"""
import argparse
import hashlib
import json
import pathlib

import cv2
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
FIXTURE = HERE / "fixtures" / "p0_canvas.json"

# --- Spécification P0 v1 (DOSSIER §4.1) -------------------------------------------------
GRID_W, GRID_H = 208, 112            # macro-cellules
CANVAS_W, CANVAS_H = 2 * GRID_W, 2 * GRID_H
TILES_X, TILES_Y, TILE = 6, 3, 32
TILE_ORIGIN = (8, 8)
MARKERS = [(0, (1, 1)), (1, (201, 1)), (2, (201, 105)), (3, (1, 105))]
CAL_LEVELS = [50 + 150 * i for i in range(7)]   # 0,05 .. 0,95 en millièmes
SCREEN_W, SCREEN_H, SCALE = 1920, 1080, 4

# --- Haar (DOSSIER §4.2), en millièmes entiers ------------------------------------------
B_BIT = {0: 300, 1: 700}
B_OFF = 500
A = 55


def test_word(tile, lane):
    """Mot de test de 96 octets : SHA-256(b'VQ-P0-CANVAS' || tile || lane || i), i = 0..2."""
    out = b""
    for i in range(3):
        out += hashlib.sha256(b"VQ-P0-CANVAS" + bytes([tile, lane, i])).digest()
    return out


def lane_active(tile, lane):
    return (tile * 4 + lane) % 7 != 3


def test_state():
    return [[test_word(t, l) if lane_active(t, l) else None for l in range(4)] for t in range(18)]


def word_bit(word, k):
    return (word[k // 8] >> (7 - k % 8)) & 1


def render_milli(state):
    # Tableau indexé [ligne y][colonne x] en sous-cellules.
    c = np.full((CANVAS_H, CANVAS_W), 500, dtype=np.int64)

    def fill_macro(x0, y0, w, h, value):
        c[2 * y0:2 * (y0 + h), 2 * x0:2 * (x0 + w)] = value

    # Marqueurs : anneau blanc d'une macro-cellule, puis 6x6 cellules issues d'OpenCV.
    dictionary = cv2.aruco.getPredefinedDictionary(cv2.aruco.DICT_4X4_50)
    for marker_id, (ox, oy) in MARKERS:
        fill_macro(ox - 1, oy - 1, 8, 8, 1000)
        img = cv2.aruco.generateImageMarker(dictionary, marker_id, 6, borderBits=1)
        for j in range(6):
            for i in range(6):
                fill_macro(ox + i, oy + j, 1, 1, 1000 if img[j, i] else 0)

    # Étalons : 7 rectangles 8x4 macro-cellules en haut (y=2) et en bas (y=106).
    for i, level in enumerate(CAL_LEVELS):
        for y in (2, 106):
            fill_macro(48 + 16 * i, y, 8, 4, level)

    # Tuiles.
    for t in range(18):
        tx = TILE_ORIGIN[0] + TILE * (t % TILES_X)
        ty = TILE_ORIGIN[1] + TILE * (t // TILES_X)
        for ly in range(TILE):
            for lx in range(TILE):
                gx, gy = tx + lx, ty + ly
                if lx in (0, 31) or ly in (0, 31):
                    fill_macro(gx, gy, 1, 1, 500)
                elif lx in (1, 30) or ly in (1, 30):
                    fill_macro(gx, gy, 1, 1, 250 if (gx + gy) % 2 == 0 else 750)
        lanes = state[t]
        for k in range(784):
            ly, lx = divmod(k, 28)
            gx, gy = tx + 2 + lx, ty + 2 + ly
            bits = []
            for lane in range(4):
                if lanes[lane] is None:
                    bits.append(None)
                elif k < 768:
                    bits.append(word_bit(lanes[lane], k))
                else:
                    bits.append(((k - 768) >> lane) & 1)
            b = B_OFF if bits[0] is None else B_BIT[bits[0]]
            h, v, d = (0 if x is None else (A if x else -A) for x in bits[1:])
            c[2 * gy, 2 * gx] = b + h + v + d          # p00 haut-gauche
            c[2 * gy, 2 * gx + 1] = b - h + v - d      # p01 haut-droit
            c[2 * gy + 1, 2 * gx] = b + h - v - d      # p10 bas-gauche
            c[2 * gy + 1, 2 * gx + 1] = b - h - v + d  # p11 bas-droit
    return c


def srgb8(milli):
    v = milli.astype(np.float64) / 1000.0
    s = np.where(v <= 0.0031308, 12.92 * v, 1.055 * np.power(v, 1.0 / 2.4) - 0.055)
    return np.floor(s * 255.0 + 0.5).astype(np.uint8)


def screen_gray(srgb):
    screen = np.full((SCREEN_H, SCREEN_W), srgb8(np.array([500]))[0], dtype=np.uint8)
    w, h = CANVAS_W * SCALE, CANVAS_H * SCALE
    ox, oy = (SCREEN_W - w) // 2, (SCREEN_H - h) // 2
    screen[oy:oy + h, ox:ox + w] = np.repeat(np.repeat(srgb, SCALE, axis=0), SCALE, axis=1)
    return screen, (ox, oy)


def check_aruco(screen, offset):
    """Détection OpenCV ; retourne les coins détectés (convention centre de pixel OpenCV)."""
    dictionary = cv2.aruco.getPredefinedDictionary(cv2.aruco.DICT_4X4_50)
    detector = cv2.aruco.ArucoDetector(dictionary, cv2.aruco.DetectorParameters())
    corners, ids, _ = detector.detectMarkers(screen)
    assert ids is not None, "aucun marqueur détecté"
    found = {int(i): c.reshape(4, 2) for i, c in zip(ids.flatten(), corners)}
    assert sorted(found) == [0, 1, 2, 3], f"IDs détectés : {sorted(found)}"
    px = 2 * SCALE  # pixels écran par macro-cellule
    result = {}
    for marker_id, (ox, oy) in MARKERS:
        x0 = offset[0] + ox * px
        y0 = offset[1] + oy * px
        x1, y1 = x0 + 6 * px, y0 + 6 * px
        # Bords en coordonnées continues ; OpenCV place le centre du pixel i en i, donc
        # un bord continu e correspond à e - 0,5.
        expected = np.array([[x0, y0], [x1, y0], [x1, y1], [x0, y1]], dtype=np.float64) - 0.5
        err = np.abs(found[marker_id] - expected).max()
        assert err <= 1.0, f"marqueur {marker_id} : écart de coin {err:.3f} px\n{found[marker_id]}\n{expected}"
        result[str(marker_id)] = {
            "detected": found[marker_id].round(3).tolist(),
            "expected": expected.tolist(),
            "max_error_px": round(float(err), 4),
        }
    return result


PROBES = [
    (0, 0), (2, 2), (4, 4), (402, 2), (404, 212), (6, 214),          # marqueurs / anneaux
    (96, 4), (128, 6), (300, 4), (302, 214),                         # étalons
    (20, 20), (16, 16), (18, 16), (16, 18), (17, 17),                # bord de tuile
    (20, 21), (21, 20), (21, 21), (130, 60), (131, 61),              # intérieur
    (74, 74), (75, 75), (73, 73),                                    # fin de tuile 0 (pilotes)
    (240, 100), (241, 101), (402, 200), (415, 223), (300, 150),
]


def generate():
    state = test_state()
    milli = render_milli(state)
    assert milli.min() >= 0 and milli.max() <= 1000
    # Zone de données : uniquement dans [135, 865].
    for t in range(18):
        tx = TILE_ORIGIN[0] + TILE * (t % TILES_X)
        ty = TILE_ORIGIN[1] + TILE * (t // TILES_X)
        zone = milli[2 * ty:2 * (ty + 32), 2 * tx:2 * (tx + 32)]
        assert zone.min() >= 135 and zone.max() <= 865
    srgb = srgb8(milli)
    screen, offset = screen_gray(srgb)
    aruco = check_aruco(screen, offset)
    be = milli.astype(">u2").tobytes()
    return {
        "profile": "P0 v1",
        "state_recipe": "lane l (0=B,1=H,2=V,3=D) de la tuile t active ssi (4*t+l) % 7 != 3 ; mot = "
                        "SHA256(b'VQ-P0-CANVAS' || u8(t) || u8(l) || u8(i)) pour i=0,1,2 concaténés (96 octets)",
        "canvas": {"width": CANVAS_W, "height": CANVAS_H},
        "canvas_milli_encoding": "u16 big-endian, ligne-major, sous-cellules",
        "canvas_milli_sha256": hashlib.sha256(be).hexdigest(),
        "srgb8_encoding": "u8 ligne-major, floor(255*srgb(v)+0.5), formule IEC 61966-2-1",
        "srgb8_sha256": hashlib.sha256(srgb.tobytes()).hexdigest(),
        "screen": {"width": SCREEN_W, "height": SCREEN_H, "scale": SCALE,
                   "offset": list(offset), "fill_srgb8": int(srgb8(np.array([500]))[0])},
        "screen_gray_sha256": hashlib.sha256(screen.tobytes()).hexdigest(),
        "probes": [{"x": x, "y": y, "milli": int(milli[y, x]), "srgb8": int(srgb[y, x])} for x, y in PROBES],
        "srgb8_of_milli": [int(v) for v in srgb8(np.arange(1001))],
        "aruco_detection": {"opencv_version": cv2.__version__, "markers": aruco},
    }


def main():
    p = argparse.ArgumentParser()
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--write", action="store_true")
    g.add_argument("--check", action="store_true")
    g.add_argument("--png", metavar="PATH", help="écrit aussi l'écran 1920x1080 rendu en PNG")
    args = p.parse_args()
    data = generate()
    if args.png:
        cv2.imwrite(args.png, screen_gray(srgb8(render_milli(test_state())))[0])
        print("WROTE", args.png)
        return
    text = json.dumps(data, indent=2, ensure_ascii=False) + "\n"
    if args.write:
        FIXTURE.parent.mkdir(parents=True, exist_ok=True)
        FIXTURE.write_text(text, encoding="utf-8")
        print("WROTE", FIXTURE)
    else:
        on_disk = json.loads(FIXTURE.read_text(encoding="utf-8"))
        keys = ["canvas_milli_sha256", "srgb8_sha256", "screen_gray_sha256", "probes", "srgb8_of_milli"]
        for k in keys:
            assert on_disk[k] == data[k], f"désaccord sur {k}"
        print("PASS: canvas P0, sRGB, écran 1920x1080 et 4 marqueurs ArUco détectés (IDs et coins).")


if __name__ == "__main__":
    main()
