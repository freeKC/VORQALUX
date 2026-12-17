"""Compare chaque capture d'écran de la zone du canvas au contenu du canvas (pixels physiques),
écrits par trame_pixels.mjs. Usage : python site/tools/trame_pixels.py <dossier>."""
import json
import sys
from PIL import Image, ImageChops

d = sys.argv[1]
cases = json.load(open(f"{d}/cas.json", encoding="utf-8"))
for c in cases:
    if c.get("error"):
        print(c["tag"], "ERREUR", c["error"])
        continue
    a = Image.open(f"{d}/{c['tag']}_ecran.png").convert("RGB")
    b = Image.open(f"{d}/{c['tag']}_canvas.png").convert("RGB")
    # Comparable seulement si la capture (pixels physiques) a la taille du canvas, à un pixel près,
    # et si le canvas porte une vraie trame (des pixels clairs et sombres).
    lum = b.convert("L")
    clairs = sum(1 for v in lum.getdata() if v > 128)
    if abs(a.width - b.width) > 1 or abs(a.height - b.height) > 1 or clairs < b.width * b.height // 10:
        print(f"{c['tag']:48s} état {c['state']:9s} NON COMPARABLE : canvas {b.width}x{b.height}, capture "
              f"{a.width}x{a.height}, pixels clairs {clairs}")
        continue
    best = None
    # La capture couvre le rectangle CSS du canvas ; à l'échelle 1,25, l'arrondi peut décaler d'un pixel.
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            w = min(a.width - max(dx, 0), b.width - max(-dx, 0))
            h = min(a.height - max(dy, 0), b.height - max(-dy, 0))
            ca = a.crop((max(dx, 0), max(dy, 0), max(dx, 0) + w, max(dy, 0) + h))
            cb = b.crop((max(-dx, 0), max(-dy, 0), max(-dx, 0) + w, max(-dy, 0) + h))
            diff = ImageChops.difference(ca, cb)
            n = sum(1 for p in diff.getdata() if p != (0, 0, 0))
            mx = max(max(ch) for ch in [diff.getextrema()[i] for i in range(3)])
            if best is None or n < best[0]:
                best = (n, mx, dx, dy, w, h)
    n, mx, dx, dy, w, h = best
    print(f"{c['tag']:48s} état {c['state']:8s} canvas {c['w']}x{c['h']} capture {a.width}x{a.height} "
          f"décalage ({dx},{dy}) comparés {w * h} différents {n} écart max {mx}")
